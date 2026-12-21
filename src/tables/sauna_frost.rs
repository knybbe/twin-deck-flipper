use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Flipper, Hole, PathStyle, Sensor, SensorKind,
    Shape, Side, TransitPath, Vec2, GRAVITY_UPPER, SLING_KICK_SPEED,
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

pub const INSERT_LEAF_1: u8 = 20;
pub const INSERT_LEAF_2: u8 = 21;
pub const INSERT_LEAF_3: u8 = 22;
pub const INSERT_STEAM_LIT: u8 = 23;
pub const INSERT_HOT_STONES: u8 = 24;
pub const INSERT_ICE_LOCK: u8 = 25;
pub const INSERT_ICE_BATH: u8 = 26;
pub const INSERT_ICICLE_BASE: u8 = 27; // 27..=29
pub const INSERT_UPPER_BONUS_BASE: u8 = 30; // 30..=32
pub const INSERT_FROST_BASE: u8 = 33; // 33..=35
pub const INSERT_AURORA: u8 = 36;

pub const FOOTPRINT: [(f32, f32); 7] = [
    (0.46, 0.20),
    (0.52, 0.14),
    (0.82, 0.14),
    (0.87, 0.19),
    (0.87, 0.40),
    (0.80, 0.44),
    (0.46, 0.44),
];

pub fn build() -> TableDef {
    let mut ids = IdGen::new();
    let deg = core::f32::consts::PI / 180.0;

    // Transit paths
    let steam_ramp_id = ids.path();
    let ice_return_id = ids.path();

    let paths = vec![
        TransitPath::new(
            steam_ramp_id,
            vec![
                n_to_world(0.41, 0.43),
                n_to_world(0.40, 0.30),
                n_to_world(0.45, 0.20),
                n_to_world(0.50, 0.18),
            ],
            vec![0.0, 0.09, 0.155, 0.16],
            Deck::Upper,
            Vec2::new(0.72, -0.22),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            ice_return_id,
            vec![
                n_to_world(0.625, 0.44),
                n_to_world(0.84, 0.50),
                n_to_world(0.80, 0.62),
                n_to_world(0.745, 0.74),
            ],
            vec![0.16, 0.11, 0.06, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.68),
            PathStyle::Wireform { wires: 2 },
        ),
    ];

    let cab = build_cabinet(&mut ids, SLING_KICK_SPEED);
    let mut lower_cols = cab.colliders;
    let mut lower_sens = cab.sensors;
    let mut lower_holes = Vec::new();
    let lower_fls = cab.flippers;

    // Orbits (§1.7): left orbit drops onto lower-left cove pops A/B; right orbit runs beneath Ice Shelf
    let l_orb = left_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.215, true);
    let r_orb = right_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.14);
    let r_arch_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.660, 0.018), (0.660, 0.118), Vec2::new(-1.0, 0.0));
    let loy_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.281, 0.088), (0.357, 0.088), Vec2::new(0.0, 1.0));
    // Shorten right orbit guide bottom slightly to ny = 0.44 so exit above Birch island (ny = 0.50) is 0.12 W clear
    if let Some(c) = lower_cols.iter_mut().find(|c| {
        matches!(c.shape, Shape::Segment { a, b, .. } if (a.x - 0.795).abs() < 0.002 && (b.x - 0.795).abs() < 0.002)
    }) {
        c.shape = Shape::Segment { a: n_to_world(0.795, 0.14), b: n_to_world(0.795, 0.44), thick: 0.004 };
    }
    if let Some(c) = lower_cols.iter_mut().find(|c| {
        matches!(c.shape, Shape::Circle { c: p, .. } if (p.x - 0.795).abs() < 0.002 && (p.y * 0.5 - 0.46).abs() < 0.002)
    }) {
        c.shape = Shape::Circle { c: n_to_world(0.795, 0.44), r: 0.006 };
    }

    // Left orbit spinner at (0.062, 0.30)
    let spinner_id = ids.sen();
    lower_sens.push(Sensor::new(
        spinner_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.025, 0.30),
            b: n_to_world(0.100, 0.30),
            thick: 0.010,
        },
        SensorKind::Spinner {
            angle: 0.0,
            ang_vel: 0.0,
            half_turns_accum: 0.0,
            dir: Vec2::new(0.0, -1.0),
        },
    ));

    // Mini-deck walls (Ice Shelf): right orbit runs under edges 2, 3, 4 (and x >= 0.795 on edge 1)
    let (md_lower, mut upper_cols) = mini_deck_walls(&mut ids, &FOOTPRINT, &[1, 2, 3, 4], &[5]);
    lower_cols.extend(md_lower);
    // Peaked back edge 1 left of right orbit guide so zero ball perches flat on ny=0.14
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.52, 0.14), (0.66, 0.118), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.66, 0.118), (0.795, 0.14), 0.0045, ColliderKind::Wall));

    // Steam Ramp sealed chute (§1.4): joins Ice Shelf left wall seamlessly at x = 0.46!
    let steam_chute = ramp_mouth(
        &mut ids,
        &mut lower_cols,
        &mut lower_sens,
        (0.36, 0.43),
        (0.46, 0.43),
        0.05,
        steam_ramp_id,
        None,
        true,
    );
    let steam_sensor = steam_chute.sensor_id;
    // Single-slope shed roof sealing chute backstop into Ice Shelf left wall x=0.46 (zero apex/valley!)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.36, 0.38), (0.46, 0.335), 0.0045, ColliderKind::Wall));

    // Lava-stone pops x3 in lower-left cove, directly under left orbit deflector exit (§2.1)
    let bumper_coords = [(0.145, 0.555), (0.290, 0.510), (0.220, 0.625)];
    let mut bumpers = Vec::new();
    for &(nx, ny) in &bumper_coords {
        let cid = ids.col();
        lower_cols.push(Collider::new(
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

    // Kiuas bobbing bash toy at (0.240, 0.310), r = 0.040, amp = 0.006
    let kiuas_id = ids.col();
    let kiuas_base = n_to_world(0.240, 0.310);
    lower_cols.push(Collider::new(
        kiuas_id,
        Deck::Lower,
        Shape::Circle { c: kiuas_base, r: 0.040 },
        ColliderKind::Bobbing {
            base: kiuas_base,
            amp: 0.006,
            period: 1.5,
            phase: 0.0,
            r: 0.040,
        },
    ));

    // L-O-Y top rollover lanes (spaced >= 0.068 W clear & below arch)
    let loy_posts = [0.205, 0.281, 0.357, 0.433];
    for &px in &loy_posts {
        let top_ny = if px < 0.22 { 0.112 } else { 0.088 };
        lower_cols.push(seg(&mut ids, Deck::Lower, (px, top_ny), (px, 0.148), 0.004, ColliderKind::Rubber));
        lower_cols.push(post(&mut ids, Deck::Lower, (px, top_ny), 0.004, ColliderKind::Rubber));
        lower_cols.push(post(&mut ids, Deck::Lower, (px, 0.148), 0.004, ColliderKind::Rubber));
    }
    let loy_lanes = [0.243, 0.319, 0.395];
    let mut rollovers = Vec::new();
    for &lx in &loy_lanes {
        let sid = ids.sen();
        lower_sens.push(Sensor::new(
            sid,
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(lx, 0.118),
                r: 0.018,
            },
            SensorKind::Rollover,
        ));
        rollovers.push(sid);
    }

    // Ice Bath saucer (lower hole) at (0.620, 0.500)
    let ice_bath_hole = ids.hole();
    lower_holes.push(
        Hole::new(
            ice_bath_hole,
            Deck::Lower,
            n_to_world(0.620, 0.500),
            0.030,
            Vec2::new(-0.65, 0.95),
        )
        .with_v_cap(1.95),
    );

    // Upper bonus standups along top-left arch & Steam Ramp approach (v0.4.1)
    let lower_bonus_specs: [((f32, f32), (f32, f32)); 3] = [
        ((0.186, 0.202), (0.208, 0.170)), // top-left arch bonus (0.081 W clear of left orbit guide)
        ((0.298, 0.418), (0.334, 0.402)), // Steam Ramp left approach
        ((0.478, 0.450), (0.518, 0.450)), // Steam Ramp right approach
    ];
    let mut bonus_standups = Vec::new();
    for (i, &(a, b)) in lower_bonus_specs.iter().enumerate() {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(a.0, a.1),
                b: n_to_world(b.0, b.1),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: 30 + i as u8 },
        ));
        bonus_standups.push(cid);
    }

    // Seal Birch Drops island with sloped top edge so right orbit exits cleanly down-left
    seal_island(&mut ids, &mut lower_cols, &[(0.77, 0.515), (0.885, 0.488), (0.885, 0.62), (0.75, 0.62)]);
    let drop_specs = [
        ((0.768, 0.504), (0.752, 0.536), (0.760, 0.520)),
        ((0.753, 0.544), (0.737, 0.576), (0.745, 0.560)),
        ((0.738, 0.584), (0.722, 0.616), (0.730, 0.600)),
    ];
    let mut drop_targets = Vec::new();
    for (idx, &(a, b, _)) in drop_specs.iter().enumerate() {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(a.0, a.1),
                b: n_to_world(b.0, b.1),
                thick: 0.006,
            },
            ColliderKind::DropTarget {
                group: 0,
                idx: idx as u8,
                sink: 0.0,
            },
        ));
        drop_targets.push(cid);
    }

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

    // Upper Deck (Ice Shelf) hardware
    let mut upper_fls = Vec::new();
    let mut upper_sens = Vec::new();
    let mut upper_holes = Vec::new();

    // Shelf flipper pivot (0.500, 0.400), len 0.100, rest +28 deg, up -22 deg
    upper_fls.push(Flipper::new(
        ids.fl(),
        Deck::Upper,
        Side::Left,
        n_to_world(0.500, 0.400),
        0.100,
        0.018,
        0.010,
        28.0 * deg,
        -22.0 * deg,
    ));

    // Shelf guides (sloped 22 deg into drain with sealed triangle underneath — zero flat perch, zero pinch wedge!)
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.46, 0.30), (0.482, 0.388), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.482, 0.415), (0.482, 0.440), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.482, 0.440), (0.588, 0.440), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.870, 0.390), (0.800, 0.412), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.800, 0.412), (0.666, 0.440), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.800, 0.412), (0.800, 0.440), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.800, 0.440), (0.666, 0.440), 0.004, ColliderKind::Wall));

    // Shelf upper drain -> ice_return wireform
    let udrain_id = ids.sen();
    upper_sens.push(Sensor::new(
        udrain_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.588, 0.434),
            b: n_to_world(0.666, 0.434),
            thick: 0.014,
        },
        SensorKind::UpperDrain { return_path: ice_return_id },
    ));

    // Frozen Lock scoop (upper hole) at (0.800, 0.200)
    let frozen_lock_hole = ids.hole();
    upper_holes.push(
        Hole::new(
            frozen_lock_hole,
            Deck::Upper,
            n_to_world(0.800, 0.200),
            0.030,
            Vec2::new(-0.80, 0.80),
        )
        .with_v_cap(1.95),
    );

    // One-way wire gate at Steam Ramp exit onto Ice Shelf (v0.4.1)
    let steam_exit_gate = wire_gate(&mut ids, &mut upper_cols, Deck::Upper, (0.516, 0.145), (0.516, 0.228), Vec2::new(1.0, 0.0));

    // Icicle standups x3 facing down at (0.58, 0.165), (0.64, 0.165), (0.70, 0.165)
    let icicle_xs = [0.58, 0.64, 0.70];
    let mut upper_standups = Vec::new();
    for (i, &ix) in icicle_xs.iter().enumerate() {
        let cid = ids.col();
        upper_cols.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Segment {
                a: n_to_world(ix - 0.022, 0.165),
                b: n_to_world(ix + 0.022, 0.165),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: i as u8 },
        ));
        upper_standups.push(cid);
    }

    // 3 Frost Bonus targets on Ice Shelf right wall facing shelf flipper (v0.4.1)
    let frost_ys = [0.275, 0.317, 0.360];
    let mut bonus_upper_targets = Vec::new();
    for (i, &fy) in frost_ys.iter().enumerate() {
        let cid = ids.col();
        upper_cols.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Segment {
                a: n_to_world(0.850, fy - 0.017),
                b: n_to_world(0.850, fy + 0.017),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: 40 + i as u8 },
        ));
        bonus_upper_targets.push(cid);
    }

    // Aurora Bonus Lane / Saucer on Ice Shelf (v0.4.1)
    let aurora_sen = ids.sen();
    upper_sens.push(Sensor::new(
        aurora_sen,
        Deck::Upper,
        Shape::Circle {
            c: n_to_world(0.640, 0.295),
            r: 0.028,
        },
        SensorKind::Rollover,
    ));

    let gates = vec![cab.shooter_gate_id, r_arch_gate, loy_gate, steam_exit_gate];

    // Inserts including guiding arrows (§2.6)
    let ice_col = hex_rgb(0x5CF0FF);
    let warm_col = hex_rgb(0xFF5A1F);
    let mut inserts = shared_inserts(ice_col, warm_col);
    inserts.extend([
        InsertDef { id: INSERT_ARROW_L_ORBIT, deck: Deck::Lower, nx: 0.072, ny: 0.56, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: ice_col },
        InsertDef { id: INSERT_ARROW_R_ORBIT, deck: Deck::Lower, nx: 0.835, ny: 0.52, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: ice_col },
        InsertDef { id: INSERT_ARROW_RAMP_1, deck: Deck::Lower, nx: 0.41, ny: 0.49, radius: 0.026, rot: 0.0, shape: InsertShape::ArrowUp, color: warm_col },
        InsertDef { id: INSERT_ARROW_SCOOP, deck: Deck::Lower, nx: 0.62, ny: 0.565, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: ice_col },
        InsertDef { id: INSERT_ARROW_HERO, deck: Deck::Lower, nx: 0.24, ny: 0.375, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: warm_col },
    ]);
    for (i, &lx) in loy_lanes.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_LEAF_1 + i as u8,
            deck: Deck::Lower,
            nx: lx,
            ny: 0.118,
            radius: 0.019,
            rot: 0.0,
            shape: InsertShape::Leaf,
            color: ice_col,
        });
    }
    inserts.push(InsertDef {
        id: INSERT_STEAM_LIT,
        deck: Deck::Lower,
        nx: 0.41,
        ny: 0.55,
        radius: 0.022,
        rot: 0.0,
        shape: InsertShape::Chevron,
        color: ice_col,
    });
    inserts.push(InsertDef {
        id: INSERT_HOT_STONES,
        deck: Deck::Lower,
        nx: 0.22,
        ny: 0.565,
        radius: 0.032,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: warm_col,
    });
    inserts.push(InsertDef {
        id: INSERT_ICE_LOCK,
        deck: Deck::Upper,
        nx: 0.80,
        ny: 0.20,
        radius: 0.042,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: ice_col,
    });
    inserts.push(InsertDef {
        id: INSERT_ICE_BATH,
        deck: Deck::Lower,
        nx: 0.62,
        ny: 0.50,
        radius: 0.042,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: ice_col,
    });
    for (i, &ix) in icicle_xs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_ICICLE_BASE + i as u8,
            deck: Deck::Upper,
            nx: ix,
            ny: 0.195,
            radius: 0.016,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: ice_col,
        });
    }
    let aurora_col = hex_rgb(0x64FFB8);
    for (i, &(a, b)) in lower_bonus_specs.iter().enumerate() {
        let mx = 0.5 * (a.0 + b.0);
        let my = 0.5 * (a.1 + b.1) + 0.022;
        inserts.push(InsertDef {
            id: INSERT_UPPER_BONUS_BASE + i as u8,
            deck: Deck::Lower,
            nx: mx,
            ny: my,
            radius: 0.017,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: aurora_col,
        });
    }
    for (i, &fy) in frost_ys.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_FROST_BASE + i as u8,
            deck: Deck::Upper,
            nx: 0.818,
            ny: fy,
            radius: 0.016,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: aurora_col,
        });
    }
    inserts.push(InsertDef {
        id: INSERT_AURORA,
        deck: Deck::Upper,
        nx: 0.640,
        ny: 0.295,
        radius: 0.036,
        rot: 0.0,
        shape: InsertShape::Ring,
        color: aurora_col,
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
            light: Some(LightSpec { color: warm_col, intensity: 2.2, radius: 0.36, height_offset: 0.09 }),
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::KiuasBashToy,
        deck: Deck::Lower,
        nx: 0.240,
        ny: 0.310,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_ARROW_HERO,
        collider_id: Some(kiuas_id),
        sensor_id: None,
        hole_id: None,
        light: Some(LightSpec { color: warm_col, intensity: 2.8, radius: 0.42, height_offset: 0.10 }),
        idx: 0,
    });
    for (i, &(_, _, (nx, ny))) in drop_specs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::BirchDropTarget,
            deck: Deck::Lower,
            nx,
            ny,
            z_off: 0.0,
            rot: -1.12,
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
        kind: PropKind::IceBathSaucer,
        deck: Deck::Lower,
        nx: 0.620,
        ny: 0.500,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_ICE_BATH,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(ice_bath_hole),
        light: Some(LightSpec { color: ice_col, intensity: 1.8, radius: 0.32, height_offset: 0.06 }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::IceHoleCup,
        deck: Deck::Upper,
        nx: 0.800,
        ny: 0.200,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_ICE_LOCK,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(frozen_lock_hole),
        light: Some(LightSpec { color: ice_col, intensity: 1.8, radius: 0.32, height_offset: 0.06 }),
        idx: 0,
    });
    for (i, &ix) in icicle_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::IcicleStandup,
            deck: Deck::Upper,
            nx: ix,
            ny: 0.165,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_ICICLE_BASE + i as u8,
            collider_id: Some(upper_standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(a, b)) in lower_bonus_specs.iter().enumerate() {
        let rot = (-(b.1 - a.1) * 2.0).atan2(b.0 - a.0);
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Lower,
            nx: 0.5 * (a.0 + b.0),
            ny: 0.5 * (a.1 + b.1),
            z_off: 0.0,
            rot,
            scale: 0.90,
            insert_id: INSERT_UPPER_BONUS_BASE + i as u8,
            collider_id: Some(bonus_standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &fy) in frost_ys.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Upper,
            nx: 0.850,
            ny: fy,
            z_off: 0.0,
            rot: -core::f32::consts::FRAC_PI_2,
            scale: 0.85,
            insert_id: INSERT_FROST_BASE + i as u8,
            collider_id: Some(bonus_upper_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 3 + i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::LeafRollover,
        deck: Deck::Upper,
        nx: 0.640,
        ny: 0.295,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.15,
        insert_id: INSERT_AURORA,
        collider_id: None,
        sensor_id: Some(aurora_sen),
        hole_id: None,
        light: Some(LightSpec { color: aurora_col, intensity: 1.6, radius: 0.30, height_offset: 0.05 }),
        idx: 9,
    });
    for (i, &lx) in loy_lanes.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::LeafRollover,
            deck: Deck::Lower,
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
        kind: PropKind::SpinnerBlade,
        deck: Deck::Lower,
        nx: 0.062,
        ny: 0.30,
        z_off: 0.025,
        rot: 0.0,
        scale: 0.72,
        insert_id: 0,
        collider_id: None,
        sensor_id: Some(spinner_id),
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
        light: Some(LightSpec { color: ice_col, intensity: 1.7, radius: 0.55, height_offset: 0.02 }),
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
        light: Some(LightSpec { color: ice_col, intensity: 1.7, radius: 0.55, height_offset: 0.02 }),
        idx: 1,
    });

    // Exhaustive shot list (14 shots, §2.1 & §7.2)
    let shots = vec![
        ShotDef { name: "left_orbit", kind: ShotTarget::Sensor(l_orb) },
        ShotDef { name: "right_orbit", kind: ShotTarget::Sensor(r_orb) },
        ShotDef { name: "steam_ramp", kind: ShotTarget::Sensor(steam_sensor) },
        ShotDef { name: "lava_pops", kind: ShotTarget::AnyCollider(bumpers.clone()) },
        ShotDef { name: "kiuas_bash", kind: ShotTarget::Collider(kiuas_id) },
        ShotDef { name: "loy_lanes", kind: ShotTarget::AnySensor(rollovers.clone()) },
        ShotDef { name: "ice_bath", kind: ShotTarget::Hole(ice_bath_hole) },
        ShotDef { name: "birch_drops", kind: ShotTarget::AnyCollider(drop_targets.clone()) },
        ShotDef { name: "ice_shelf_entry", kind: ShotTarget::UpperDeckEntry },
        ShotDef { name: "shelf_flipper", kind: ShotTarget::UpperFlipperHit },
        ShotDef { name: "frozen_lock", kind: ShotTarget::Hole(frozen_lock_hole) },
        ShotDef { name: "icicle_standups", kind: ShotTarget::AnyCollider(upper_standups.clone()) },
        ShotDef { name: "slingshots", kind: ShotTarget::AnyCollider(cab.sling_ids.clone()) },
        ShotDef { name: "left_spinner", kind: ShotTarget::Sensor(spinner_id) },
        ShotDef { name: "upper_bonus_standups", kind: ShotTarget::AnyCollider(bonus_standups.clone()) },
        ShotDef { name: "frost_bonus_targets", kind: ShotTarget::AnyCollider(bonus_upper_targets.clone()) },
        ShotDef { name: "aurora_bonus_lane", kind: ShotTarget::Sensor(aurora_sen) },
    ];

    TableDef {
        id: TableId::SaunaFrost,
        name: "Sauna & Frost",
        subtitle: "Nordic Cedar & Ice Neon",
        rules: RulesId::Sauna,
        brass_cabinet: false,
        upper_gravity: GRAVITY_UPPER,
        upper_extra_pitch_deg: 0.0,
        upper_post_style: PostStyle::FrostedAcrylic,
        footprint: FOOTPRINT.to_vec(),
        under_lanes: vec![((0.795, 0.10), (0.885, 0.46))],
        chutes: vec![steam_chute],
        shots,
        art: ArtSpec {
            seed: 0x5A0A_F057,
            palette: Palette {
                primary: hex_rgb(0x26160C),
                secondary: hex_rgb(0x3C2415),
                accent: ice_col,
                glow: warm_col,
                stone_or_dark: hex_rgb(0x181513),
                upper_tint: [0.36, 0.90, 1.0, 0.08],
                rim_glow: ice_col,
                rail_metal: [0.92, 0.96, 1.0],
                rail_rough: 0.12,
            },
            inserts,
            gi_color_dark: [0.68, 0.90, 1.0],
            gi_color_light: [1.0, 0.94, 0.86],
            accent_hex: "#5CF0FF",
            card_colors: ["#26160C", "#5CF0FF", "#FF5A1F"],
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
            MajorShotRef { sensor: steam_sensor, side_tag: 1 },
            MajorShotRef { sensor: l_orb, side_tag: 1 },
            MajorShotRef { sensor: r_orb, side_tag: 2 },
        ],
        handles: TableHandles {
            drain_sensor: cab.drain_sensor,
            upper_drain_sensor: udrain_id,
            plunger_gate_sensor: cab.plunger_gate_sensor,
            left_orbit_sensor: l_orb,
            right_orbit_sensor: r_orb,
            centre_return_path: ice_return_id,
            drop_targets,
            bumpers,
            upper_bumpers: Vec::new(),
            standups: Vec::new(),
            upper_standups,
            slings: cab.sling_ids,
            rollovers: rollovers.clone(),
            ramp_sensors: vec![steam_sensor],
            spinner_sensor: Some(spinner_id),
            orbit_spinner_sensor: Some(spinner_id),
            kickback_sensor: Some(kb_sen),
            diverter_sensor: None,
            primary_hole: Some(frozen_lock_hole),
            lower_hole: Some(ice_bath_hole),
            drop_hole: None,
            vuk_hole: None,
            shield_collider: None,
            core_collider: None,
            kiuas_toy_collider: Some(kiuas_id),
            vault_door_collider: None,
            captive_collider: None,
            vari_collider: None,
            cart_lane_sensor: None,
            beacon_sensor: None,
            bonus_standups,
            bonus_rollovers: Vec::new(),
            bonus_upper_targets,
            bonus_upper_lane: Some(aurora_sen),
            gates,
            skill_rollover_sensor: Some(rollovers[1]),
        },
    }
}
