use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Flipper, Hole, PathStyle, Sensor, SensorKind,
    Shape, Side, TransitPath, Vec2, GRAVITY_UPPER, SLING_KICK_SPEED,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PostStyle,
    PropDef, PropKind, INSERT_ARROW_HERO, INSERT_ARROW_RAMP_1, INSERT_ARROW_RAMP_2,
    INSERT_ARROW_R_ORBIT, INSERT_ARROW_SCOOP,
};
use crate::tables::shell::{
    build_cabinet, left_orbit, mini_deck_walls, post, ramp_mouth, right_orbit, seg, wire_gate,
    IdGen,
};
use crate::tables::{MajorShotRef, RulesId, ShotDef, ShotTarget, TableDef, TableHandles, TableId};

pub const INSERT_DYN_BASE: u8 = 20; // 20..=22
pub const INSERT_SPIRAL_LIT: u8 = 23;
pub const INSERT_VAULT_OPEN: u8 = 24;
pub const INSERT_GOLD_LOCK: u8 = 25;
pub const INSERT_VARI: u8 = 26;
pub const INSERT_ASSAY_1: u8 = 27;
pub const INSERT_ASSAY_2: u8 = 28;
pub const INSERT_PROSPECTOR_BASE: u8 = 30; // 30..=32
pub const INSERT_GOLD_VEIN_BASE: u8 = 33; // 33..=36
pub const INSERT_ASSAY_BONUS_BASE: u8 = 37; // 37..=39

pub const FOOTPRINT: [(f32, f32); 5] = [
    (0.42, 0.10),
    (0.86, 0.10),
    (0.86, 0.40),
    (0.36, 0.40),
    (0.36, 0.20),
];

pub fn build() -> TableDef {
    let mut ids = IdGen::new();
    let deg = core::f32::consts::PI / 180.0;

    let mine_shaft_id = ids.path();
    let vault_return_id = ids.path();
    let spiral_id = ids.path();
    let vuk_id = ids.path();

    let paths = vec![
        TransitPath::new(
            mine_shaft_id,
            vec![
                n_to_world(0.67, 0.44),
                n_to_world(0.74, 0.30),
                n_to_world(0.86, 0.18),
                n_to_world(0.80, 0.10),
                n_to_world(0.72, 0.14),
            ],
            vec![0.0, 0.12, 0.18, 0.18, 0.16],
            Deck::Upper,
            Vec2::new(-0.95, -0.45),
            PathStyle::Wireform { wires: 3 },
        ),
        TransitPath::new(
            vault_return_id,
            vec![
                n_to_world(0.60, 0.40),
                n_to_world(0.80, 0.55),
                n_to_world(0.745, 0.74),
            ],
            vec![0.16, 0.09, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.68),
            PathStyle::Wireform { wires: 2 },
        ),
        // 360 deg helical wireform loop around (0.12, 0.14) -> left inlane
        TransitPath::new(
            spiral_id,
            vec![
                n_to_world(0.31, 0.45),
                n_to_world(0.22, 0.10),
                n_to_world(0.06, 0.14),
                n_to_world(0.10, 0.22),
                n_to_world(0.03, 0.50),
                n_to_world(0.155, 0.725),
            ],
            vec![0.0, 0.14, 0.22, 0.20, 0.10, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.68),
            PathStyle::Helix { turns: 1.0, radius: 0.030 },
        ),
        // VUK pocket lift straight into Vault Chamber
        TransitPath::new(
            vuk_id,
            vec![
                n_to_world(0.390, 0.300),
                n_to_world(0.415, 0.280),
                n_to_world(0.440, 0.260),
            ],
            vec![0.0, 0.12, 0.16],
            Deck::Upper,
            Vec2::new(1.35, -1.08),
            PathStyle::Lift,
        )
        .with_fixed_duration(0.42),
    ];

    let cab = build_cabinet(&mut ids, SLING_KICK_SPEED);
    let mut lower_cols = cab.colliders;
    let mut lower_sens = cab.sensors;
    let mut lower_holes = Vec::new();
    let mut lower_fls = cab.flippers;

    // NO left orbit guide (§2.4): plunge falls directly into Gold Nugget pops A/C -> upper-left flipper!
    let l_orb = left_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.215, false);
    let r_orb = right_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.125);
    let r_arch_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.608, 0.008), (0.608, 0.078), Vec2::new(-1.0, 0.0));

    // 3 top-arch Prospector Bonus Lanes strictly above Vault Chamber (v0.4.1)
    // Flush star rollovers keep the curved top arch completely pinch-free above the peaked Vault edge (ny=0.078)
    let prospector_xs = [0.484f32, 0.560, 0.636];
    let mut bonus_rollovers = Vec::new();
    for &lx in &prospector_xs {
        let sid = ids.sen();
        lower_sens.push(Sensor::new(
            sid,
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(lx, 0.044),
                r: 0.024,
            },
            SensorKind::Rollover,
        ));
        bonus_rollovers.push(sid);
    }

    // Upper-left Assay Bonus Standup Bank above spiral orbit (v0.4.1)
    let assay_bonus_specs: [((f32, f32), (f32, f32)); 3] = [
        ((0.074, 0.140), (0.098, 0.114)),
        ((0.106, 0.106), (0.136, 0.085)),
        ((0.146, 0.079), (0.178, 0.062)),
    ];
    let mut bonus_standups = Vec::new();
    for (i, &(a, b)) in assay_bonus_specs.iter().enumerate() {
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

    // Mini-deck walls (Vault Chamber + Mine-Shaft): right orbit under edges 0/1; Vault VUK pocket on edge 3!
    let (md_lower, mut upper_cols) = mini_deck_walls(&mut ids, &FOOTPRINT, &[0, 1, 2, 3], &[2]);
    lower_cols.extend(md_lower);
    // Peaked back edge 0 left of right orbit guide so zero ball perches flat on ny=0.10
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.42, 0.10), (0.608, 0.078), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.608, 0.078), (0.795, 0.10), 0.0045, ColliderKind::Wall));
    // Edge 2 split around Mine-Shaft chute (0.61..0.73) and Vari-Target backstop (0.44..0.52)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.795, 0.40), (0.73, 0.40), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.61, 0.40), (0.52, 0.40), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.44, 0.40), (0.36, 0.40), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.52, 0.40), (0.44, 0.40), 0.0045, ColliderKind::Rubber));
    // Edge 3 split around Vault Door opening (ny 0.26..0.34)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.36, 0.40), (0.36, 0.34), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.36, 0.26), (0.36, 0.20), 0.0045, ColliderKind::Wall));
    // Sealed funnel walls of Vault VUK pocket (guides shots cleanly into vuk_hole at (0.390, 0.300) instead of bouncing out)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.36, 0.26), (0.42, 0.285), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.42, 0.285), (0.42, 0.315), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.42, 0.315), (0.36, 0.34), 0.004, ColliderKind::Wall));

    // Gold Nugget pop bumpers x3 (lower-left!) — B/C adjusted within ±0.01 for >= 0.068 W clearance to Vault wall
    let bumper_coords = [(0.140, 0.240), (0.258, 0.160), (0.241, 0.320)];
    let mut bumpers = Vec::new();
    for &(bx, by) in &bumper_coords {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Circle { c: n_to_world(bx, by), r: 0.045 },
            ColliderKind::Bumper,
        ));
        bumpers.push(cid);
    }

    // Upper-left flipper (Lower Deck!) pivot (0.050, 0.405), len 0.100, rest +30 deg, up -20 deg
    lower_fls.push(Flipper::new(
        ids.fl(),
        Deck::Lower,
        Side::Left,
        n_to_world(0.050, 0.405),
        0.100,
        0.018,
        0.010,
        30.0 * deg,
        -20.0 * deg,
    ));

    // Vault Door (RotatingDoor, r=0.046) set into footprint's left wall at (0.360, 0.300)
    let vault_door_id = ids.col();
    lower_cols.push(Collider::new(
        vault_door_id,
        Deck::Lower,
        Shape::Circle { c: n_to_world(0.360, 0.300), r: 0.046 },
        ColliderKind::RotatingDoor {
            centre: n_to_world(0.360, 0.300),
            r: 0.046,
        },
    ));

    // Vault VUK pocket hole (0.390, 0.300) -> VUK to chamber (0.44, 0.26)
    let vuk_hole = ids.hole();
    lower_holes.push(
        Hole::new(
            vuk_hole,
            Deck::Lower,
            n_to_world(0.390, 0.300),
            0.030,
            Vec2::new(0.40, 0.40),
        )
        .with_v_cap(3.3)
        .with_route(vuk_id),
    );

    // Mine-Shaft Loop sealed chute joining footprint front wall at ny = 0.40
    let mine_chute = ramp_mouth(
        &mut ids,
        &mut lower_cols,
        &mut lower_sens,
        (0.61, 0.44),
        (0.73, 0.44),
        0.04,
        mine_shaft_id,
        None,
        true,
    );
    // Left Spiral Wireform Orbit sealed chute: freestanding, single-slope shed roof into Vault wall x=0.36
    let spiral_chute = ramp_mouth(
        &mut ids,
        &mut lower_cols,
        &mut lower_sens,
        (0.27, 0.45),
        (0.35, 0.45),
        0.06,
        spiral_id,
        None,
        true,
    );
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.27, 0.39), (0.36, 0.34), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.35, 0.39), (0.36, 0.39), 0.0045, ColliderKind::Wall));

    // Vari-Target lane: x = 0.44..0.52 (clear 0.072 W), face at ny = 0.425 (pushes 0.04 W to ny = 0.405, strictly outside footprint!)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.44, 0.40), (0.44, 0.50), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.52, 0.40), (0.52, 0.50), 0.004, ColliderKind::Wall));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.44, 0.50), 0.005, ColliderKind::Rubber));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.52, 0.50), 0.005, ColliderKind::Rubber));
    let vari_id = ids.col();
    lower_cols.push(Collider::new(
        vari_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.448, 0.425),
            b: n_to_world(0.512, 0.425),
            thick: 0.007,
        },
        ColliderKind::VariTarget {
            axis: Vec2::new(0.0, -1.0),
            travel: 0.04,
        },
    ));

    // Minecart Kickout (lower hole) at (0.700, 0.550), kicks toward upper-left flipper!
    let minecart_hole = ids.hole();
    lower_holes.push(
        Hole::new(
            minecart_hole,
            Deck::Lower,
            n_to_world(0.700, 0.550),
            0.030,
            Vec2::new(-1.75, -0.80),
        )
        .with_v_cap(1.95),
    );

    // Dynamite drops x3 facing right, backed by left outer wall (x=0.050, ny 0.57/0.60/0.63)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.036, 0.548), (0.036, 0.652), 0.004, ColliderKind::Wall));
    let dyn_ys = [0.57, 0.60, 0.63];
    let mut drop_targets = Vec::new();
    for (i, &dy) in dyn_ys.iter().enumerate() {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(0.050, dy - 0.014),
                b: n_to_world(0.050, dy + 0.014),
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

    // Subtle right-wall rubber shoulder beneath right orbit exit (catches vertical x=0.84..0.86 drops without looping into minecart)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.885, 0.620), (0.842, 0.650), 0.0045, ColliderKind::Rubber));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.842, 0.650), (0.885, 0.672), 0.0045, ColliderKind::Rubber));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.842, 0.650), 0.005, ColliderKind::Rubber));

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

    // Upper Deck: Vault Chamber hardware
    let mut upper_sens = Vec::new();
    let mut upper_holes = Vec::new();

    // Chamber funnel leading to exit at (0.56, 0.40) -> (0.64, 0.40)
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.36, 0.36), (0.56, 0.39), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.86, 0.34), (0.64, 0.39), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.36, 0.39), (0.56, 0.39), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.86, 0.39), (0.64, 0.39), 0.004, ColliderKind::Wall));

    let udrain_id = ids.sen();
    upper_sens.push(Sensor::new(
        udrain_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.562, 0.394),
            b: n_to_world(0.638, 0.394),
            thick: 0.014,
        },
        SensorKind::UpperDrain { return_path: vault_return_id },
    ));

    // Gold Rush Lock scoop (upper hole) at (0.780, 0.160)
    let gold_lock_hole = ids.hole();
    upper_holes.push(
        Hole::new(
            gold_lock_hole,
            Deck::Upper,
            n_to_world(0.780, 0.160),
            0.030,
            Vec2::new(-1.15, 0.50),
        )
        .with_v_cap(1.95),
    );

    // Brass one-way wire gates at Mine-Shaft ramp exit (sweeps LEFT across Assay & Gold-Vein!) & Vault VUK exit (aims under gate into Gold Lock!) (v0.4.1)
    let mine_exit_gate = wire_gate(&mut ids, &mut upper_cols, Deck::Upper, (0.700, 0.104), (0.700, 0.158), Vec2::new(-1.0, 0.0));
    let vuk_exit_gate = wire_gate(&mut ids, &mut upper_cols, Deck::Upper, (0.456, 0.210), (0.456, 0.295), Vec2::new(1.0, 0.0));

    // 4 Gold-Vein Upper Bonus Targets inside Vault Chamber (v0.4.1)
    let gold_vein_specs: [((f32, f32), (f32, f32)); 4] = [
        ((0.415, 0.155), (0.445, 0.125)),
        ((0.646, 0.114), (0.684, 0.114)),
        ((0.382, 0.245), (0.382, 0.285)),
        ((0.840, 0.235), (0.840, 0.280)),
    ];
    let mut bonus_upper_targets = Vec::new();
    for (i, &(a, b)) in gold_vein_specs.iter().enumerate() {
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

    // Assay standups x2 facing down at (0.50, 0.13) and (0.58, 0.13)
    let mut upper_standups = Vec::new();
    for (i, &ax) in [0.50, 0.58].iter().enumerate() {
        let cid = ids.col();
        upper_cols.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Segment {
                a: n_to_world(ax - 0.022, 0.13),
                b: n_to_world(ax + 0.022, 0.13),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: i as u8 },
        ));
        upper_standups.push(cid);
    }

    let gates = vec![cab.shooter_gate_id, r_arch_gate, mine_exit_gate, vuk_exit_gate];

    let gold = hex_rgb(0xFFD84A);
    let orange = hex_rgb(0xFF9F2E);
    let mut inserts = shared_inserts(gold, orange);
    inserts.extend([
        InsertDef { id: INSERT_ARROW_R_ORBIT, deck: Deck::Lower, nx: 0.835, ny: 0.52, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: gold },
        InsertDef { id: INSERT_ARROW_RAMP_1, deck: Deck::Lower, nx: 0.67, ny: 0.50, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: orange },
        InsertDef { id: INSERT_ARROW_RAMP_2, deck: Deck::Lower, nx: 0.31, ny: 0.51, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: gold },
        InsertDef { id: INSERT_ARROW_SCOOP, deck: Deck::Lower, nx: 0.64, ny: 0.58, radius: 0.022, rot: 0.6, shape: InsertShape::ArrowUp, color: gold },
        InsertDef { id: INSERT_ARROW_HERO, deck: Deck::Lower, nx: 0.295, ny: 0.31, radius: 0.022, rot: 1.57, shape: InsertShape::ArrowUp, color: orange },
        InsertDef { id: INSERT_SPIRAL_LIT, deck: Deck::Lower, nx: 0.31, ny: 0.555, radius: 0.020, rot: 0.0, shape: InsertShape::Chevron, color: gold },
        InsertDef { id: INSERT_VAULT_OPEN, deck: Deck::Lower, nx: 0.34, ny: 0.30, radius: 0.028, rot: 0.0, shape: InsertShape::Ring, color: gold },
        InsertDef { id: INSERT_GOLD_LOCK, deck: Deck::Upper, nx: 0.78, ny: 0.16, radius: 0.042, rot: 0.0, shape: InsertShape::Ring, color: gold },
        InsertDef { id: INSERT_VARI, deck: Deck::Lower, nx: 0.48, ny: 0.515, radius: 0.022, rot: 0.0, shape: InsertShape::Diamond, color: orange },
        InsertDef { id: INSERT_ASSAY_1, deck: Deck::Upper, nx: 0.50, ny: 0.165, radius: 0.016, rot: 0.0, shape: InsertShape::Diamond, color: gold },
        InsertDef { id: INSERT_ASSAY_2, deck: Deck::Upper, nx: 0.58, ny: 0.165, radius: 0.016, rot: 0.0, shape: InsertShape::Diamond, color: gold },
    ]);
    for (i, &dy) in dyn_ys.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_DYN_BASE + i as u8,
            deck: Deck::Lower,
            nx: 0.088,
            ny: dy,
            radius: 0.014,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: hex_rgb(0xFF453A),
        });
    }
    let emerald_hi = hex_rgb(0x3EFFA8);
    for (i, &lx) in prospector_xs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_PROSPECTOR_BASE + i as u8,
            deck: Deck::Lower,
            nx: lx,
            ny: 0.048,
            radius: 0.018,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: gold,
        });
    }
    for (i, &(a, b)) in gold_vein_specs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_GOLD_VEIN_BASE + i as u8,
            deck: Deck::Upper,
            nx: 0.5 * (a.0 + b.0) + if i == 2 { 0.022 } else if i == 3 { -0.022 } else { 0.0 },
            ny: 0.5 * (a.1 + b.1) + if i <= 1 { 0.020 } else { 0.0 },
            radius: 0.014,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: emerald_hi,
        });
    }
    for (i, &(a, b)) in assay_bonus_specs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_ASSAY_BONUS_BASE + i as u8,
            deck: Deck::Lower,
            nx: 0.5 * (a.0 + b.0) + 0.022,
            ny: 0.5 * (a.1 + b.1) + 0.016,
            radius: 0.014,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: orange,
        });
    }

    let mut props = Vec::new();
    for (i, &(bx, by)) in bumper_coords.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::GoldNuggetBumper,
            deck: Deck::Lower,
            nx: bx,
            ny: by,
            z_off: 0.0,
            rot: i as f32 * 0.9,
            scale: 1.0,
            insert_id: 0,
            collider_id: Some(bumpers[i]),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec { color: gold, intensity: 2.0, radius: 0.34, height_offset: 0.085 }),
            idx: i as u8,
        });
    }
    props.push(PropDef {
        kind: PropKind::VaultWheelDoor,
        deck: Deck::Lower,
        nx: 0.360,
        ny: 0.300,
        z_off: 0.0,
        rot: core::f32::consts::FRAC_PI_2,
        scale: 1.0,
        insert_id: INSERT_VAULT_OPEN,
        collider_id: Some(vault_door_id),
        sensor_id: None,
        hole_id: Some(vuk_hole),
        light: Some(LightSpec { color: gold, intensity: 2.4, radius: 0.38, height_offset: 0.08 }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::VaultVukPocket,
        deck: Deck::Lower,
        nx: 0.390,
        ny: 0.300,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: 0,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(vuk_hole),
        light: None,
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::VaultScoopCup,
        deck: Deck::Upper,
        nx: 0.780,
        ny: 0.160,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_GOLD_LOCK,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(gold_lock_hole),
        light: Some(LightSpec { color: gold, intensity: 1.8, radius: 0.32, height_offset: 0.06 }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::MinecartKickout,
        deck: Deck::Lower,
        nx: 0.700,
        ny: 0.550,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_ARROW_SCOOP,
        collider_id: None,
        sensor_id: None,
        hole_id: Some(minecart_hole),
        light: Some(LightSpec { color: orange, intensity: 1.8, radius: 0.30, height_offset: 0.06 }),
        idx: 0,
    });
    props.push(PropDef {
        kind: PropKind::VariTargetToy,
        deck: Deck::Lower,
        nx: 0.480,
        ny: 0.425,
        z_off: 0.0,
        rot: 0.0,
        scale: 1.0,
        insert_id: INSERT_VARI,
        collider_id: Some(vari_id),
        sensor_id: None,
        hole_id: None,
        light: None,
        idx: 0,
    });
    for (i, &dy) in dyn_ys.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::DynamiteDropTarget,
            deck: Deck::Lower,
            nx: 0.050,
            ny: dy,
            z_off: 0.0,
            rot: core::f32::consts::FRAC_PI_2,
            scale: 0.72,
            insert_id: INSERT_DYN_BASE + i as u8,
            collider_id: Some(drop_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &ax) in [0.50, 0.58].iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::AssayStandup,
            deck: Deck::Upper,
            nx: ax,
            ny: 0.130,
            z_off: 0.0,
            rot: 0.0,
            scale: 0.90,
            insert_id: INSERT_ASSAY_1 + i as u8,
            collider_id: Some(upper_standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &lx) in prospector_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::IslandGate,
            deck: Deck::Lower,
            nx: lx,
            ny: 0.048,
            z_off: 0.0,
            rot: 0.0,
            scale: 0.90,
            insert_id: INSERT_PROSPECTOR_BASE + i as u8,
            collider_id: None,
            sensor_id: Some(bonus_rollovers[i]),
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(a, b)) in gold_vein_specs.iter().enumerate() {
        let rot = (-(b.1 - a.1) * 2.0).atan2(b.0 - a.0);
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Upper,
            nx: 0.5 * (a.0 + b.0),
            ny: 0.5 * (a.1 + b.1),
            z_off: 0.0,
            rot,
            scale: 0.85,
            insert_id: INSERT_GOLD_VEIN_BASE + i as u8,
            collider_id: Some(bonus_upper_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(a, b)) in assay_bonus_specs.iter().enumerate() {
        let rot = (-(b.1 - a.1) * 2.0).atan2(b.0 - a.0);
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Lower,
            nx: 0.5 * (a.0 + b.0),
            ny: 0.5 * (a.1 + b.1),
            z_off: 0.0,
            rot,
            scale: 0.85,
            insert_id: INSERT_ASSAY_BONUS_BASE + i as u8,
            collider_id: Some(bonus_standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 4 + i as u8,
        });
    }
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
    for i in 0..4 {
        let t = i as f32 / 3.0;
        props.push(PropDef {
            kind: PropKind::MineCartArch,
            deck: Deck::Lower,
            nx: 0.67 + t * 0.14,
            ny: 0.43 - t * 0.22,
            z_off: 0.02 + t * 0.16,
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
    for (i, &(lnx, lny, lz)) in [(0.66, 0.42, 0.11), (0.76, 0.28, 0.22)].iter().enumerate() {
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
            light: Some(LightSpec { color: orange, intensity: 1.8, radius: 0.34, height_offset: 0.0 }),
            idx: i as u8,
        });
    }

    let shots = vec![
        ShotDef { name: "spiral_orbit", kind: ShotTarget::Sensor(spiral_chute.sensor_id) },
        ShotDef { name: "right_orbit", kind: ShotTarget::Sensor(r_orb) },
        ShotDef { name: "mine_shaft", kind: ShotTarget::Sensor(mine_chute.sensor_id) },
        ShotDef { name: "nugget_pops", kind: ShotTarget::AnyCollider(bumpers.clone()) },
        ShotDef { name: "vault_door", kind: ShotTarget::Collider(vault_door_id) },
        ShotDef { name: "vault_vuk", kind: ShotTarget::Hole(vuk_hole) },
        ShotDef { name: "vari_target", kind: ShotTarget::Collider(vari_id) },
        ShotDef { name: "minecart_kickout", kind: ShotTarget::Hole(minecart_hole) },
        ShotDef { name: "dynamite_drops", kind: ShotTarget::AnyCollider(drop_targets.clone()) },
        ShotDef { name: "chamber_entry", kind: ShotTarget::UpperDeckEntry },
        ShotDef { name: "gold_lock", kind: ShotTarget::Hole(gold_lock_hole) },
        ShotDef { name: "assay_standups", kind: ShotTarget::AnyCollider(upper_standups.clone()) },
        ShotDef { name: "slingshots", kind: ShotTarget::AnyCollider(cab.sling_ids.clone()) },
        ShotDef { name: "prospector_lanes", kind: ShotTarget::AnySensor(bonus_rollovers.clone()) },
        ShotDef { name: "gold_vein_targets", kind: ShotTarget::AnyCollider(bonus_upper_targets.clone()) },
        ShotDef { name: "assay_bonus_bank", kind: ShotTarget::AnyCollider(bonus_standups.clone()) },
    ];

    TableDef {
        id: TableId::CanyonVault,
        name: "Canyon Vault",
        subtitle: "Emerald Felt & Gold Rush Brass",
        rules: RulesId::Canyon,
        brass_cabinet: false,
        upper_gravity: GRAVITY_UPPER,
        upper_extra_pitch_deg: 0.0,
        upper_post_style: PostStyle::Brass,
        footprint: FOOTPRINT.to_vec(),
        under_lanes: vec![
            ((0.795, 0.10), (0.885, 0.46)),
            ((0.36, 0.26), (0.42, 0.34)),
        ],
        chutes: vec![mine_chute.clone(), spiral_chute.clone()],
        shots,
        art: ArtSpec {
            seed: 0xCA47_601D,
            palette: Palette {
                primary: hex_rgb(0x2E1810),
                secondary: hex_rgb(0x0D3324),
                accent: gold,
                glow: orange,
                stone_or_dark: hex_rgb(0x1B0E09),
                upper_tint: [0.68, 0.44, 0.14, 0.08],
                rim_glow: gold,
                rail_metal: hex_rgb(0xEAC04B),
                rail_rough: 0.18,
            },
            inserts,
            gi_color_dark: [1.0, 0.86, 0.62],
            gi_color_light: [1.0, 0.94, 0.84],
            accent_hex: "#FFD84A",
            card_colors: ["#2E1810", "#0D3324", "#FFD84A"],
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
            flippers: Vec::new(),
            sensors: upper_sens,
            holes: upper_holes,
        },
        paths,
        props,
        major_shots: vec![
            MajorShotRef { sensor: spiral_chute.sensor_id, side_tag: 1 },
            MajorShotRef { sensor: mine_chute.sensor_id, side_tag: 2 },
            MajorShotRef { sensor: r_orb, side_tag: 2 },
        ],
        handles: TableHandles {
            drain_sensor: cab.drain_sensor,
            upper_drain_sensor: udrain_id,
            plunger_gate_sensor: cab.plunger_gate_sensor,
            left_orbit_sensor: l_orb,
            right_orbit_sensor: r_orb,
            centre_return_path: vault_return_id,
            drop_targets,
            bumpers,
            upper_bumpers: Vec::new(),
            standups: Vec::new(),
            upper_standups,
            slings: cab.sling_ids,
            rollovers: Vec::new(),
            ramp_sensors: vec![mine_chute.sensor_id, spiral_chute.sensor_id],
            spinner_sensor: None,
            orbit_spinner_sensor: None,
            kickback_sensor: Some(kb_sen),
            diverter_sensor: None,
            primary_hole: Some(gold_lock_hole),
            lower_hole: Some(minecart_hole),
            drop_hole: None,
            vuk_hole: Some(vuk_hole),
            shield_collider: None,
            core_collider: None,
            kiuas_toy_collider: None,
            vault_door_collider: Some(vault_door_id),
            captive_collider: None,
            vari_collider: Some(vari_id),
            cart_lane_sensor: None,
            beacon_sensor: None,
            bonus_standups,
            bonus_rollovers,
            bonus_upper_targets,
            bonus_upper_lane: None,
            gates,
            skill_rollover_sensor: None,
        },
    }
}
