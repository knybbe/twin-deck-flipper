use crate::physics::{
    n_to_world, Collider, ColliderKind, Deck, Flipper, Hole, PathStyle, Sensor, SensorKind,
    Shape, Side, TransitPath, Vec2, GRAVITY_UPPER, SLING_KICK_SPEED,
};
use crate::tables::art::{
    hex_rgb, shared_inserts, ArtSpec, InsertDef, InsertShape, LightSpec, Palette, PostStyle,
    PropDef, PropKind, INSERT_ARROW_HERO, INSERT_ARROW_L_ORBIT, INSERT_ARROW_RAMP_1,
    INSERT_ARROW_RAMP_2, INSERT_ARROW_R_ORBIT, INSERT_ARROW_SCOOP,
};
use crate::tables::shell::{
    build_cabinet, left_orbit, mini_deck_walls, post, ramp_mouth, right_orbit, seg, wire_gate,
    IdGen,
};
use crate::tables::{MajorShotRef, RulesId, ShotDef, ShotTarget, TableDef, TableHandles, TableId};

pub const INSERT_CORE_LOCK: u8 = 20;
pub const INSERT_COOLANT_1: u8 = 21;
pub const INSERT_COOLANT_2: u8 = 22;
pub const INSERT_OVERDRIVE: u8 = 23;
pub const INSERT_CORE_RING: u8 = 24;
pub const INSERT_CAP_BASE: u8 = 25; // 25..=28
pub const INSERT_KICKBACK: u8 = 29;
pub const INSERT_COOLANT_LANE_BASE: u8 = 30; // 30..=32
pub const INSERT_PLASMA_BONUS_BASE: u8 = 33; // 33..=35
pub const INSERT_BONUS_X_BASE: u8 = 36; // 36..=38

pub const FOOTPRINT: [(f32, f32); 7] = [
    (0.06, 0.40),
    (0.06, 0.15),
    (0.12, 0.10),
    (0.50, 0.10),
    (0.56, 0.18),
    (0.56, 0.34),
    (0.50, 0.40),
];

pub fn build() -> TableDef {
    let mut ids = IdGen::new();
    let deg = core::f32::consts::PI / 180.0;

    let ramp_l_id = ids.path();
    let ramp_r_id = ids.path();
    let mezz_return_id = ids.path();

    // Plasma Ramp L (z=0.12 at crossing) -> right inlane; Ramp R (z=0.22 at crossing) -> Mezzanine!
    let paths = vec![
        TransitPath::new(
            ramp_l_id,
            vec![
                n_to_world(0.29, 0.45),
                n_to_world(0.40, 0.26),
                n_to_world(0.62, 0.16),
                n_to_world(0.84, 0.30),
                n_to_world(0.80, 0.60),
                n_to_world(0.745, 0.74),
            ],
            vec![0.0, 0.12, 0.12, 0.12, 0.06, 0.0],
            Deck::Lower,
            Vec2::new(0.0, 0.68),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            ramp_r_id,
            vec![
                n_to_world(0.73, 0.44),
                n_to_world(0.66, 0.28),
                n_to_world(0.52, 0.16),
                n_to_world(0.46, 0.14),
            ],
            vec![0.0, 0.18, 0.22, 0.16],
            Deck::Upper,
            Vec2::new(-0.48, 0.22),
            PathStyle::AcrylicRamp,
        ),
        TransitPath::new(
            mezz_return_id,
            vec![
                n_to_world(0.29, 0.40),
                n_to_world(0.16, 0.48),
                n_to_world(0.155, 0.725),
            ],
            vec![0.16, 0.10, 0.0],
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

    // Left orbit (under-lane beneath Mezzanine!) + Right orbit with Turbine spinner
    let l_orb = left_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.215, true);
    let r_orb = right_orbit(&mut ids, &mut lower_cols, &mut lower_sens, 0.125);
    let r_arch_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.795, 0.125), (0.795, 0.058), Vec2::new(-1.0, 0.0));

    // 3 upper Coolant Bonus Rollover Lanes at the top arch (v0.4.1)
    // Flush star rollovers keep the top arch wide open and pinch-free into the left orbit & Mezzanine
    let coolant_gate = wire_gate(&mut ids, &mut lower_cols, Deck::Lower, (0.600, 0.012), (0.600, 0.145), Vec2::new(-1.0, 0.0));
    let coolant_xs = [0.524f32, 0.600, 0.676];
    let mut bonus_rollovers = Vec::new();
    for &lx in &coolant_xs {
        let sid = ids.sen();
        lower_sens.push(Sensor::new(
            sid,
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(lx, 0.056),
                r: 0.024,
            },
            SensorKind::Rollover,
        ));
        bonus_rollovers.push(sid);
    }

    // Mini-deck walls (Reactor Mezzanine): left orbit runs under edges 0, 1, x < 0.28 on edge 2, x < 0.105 on edge 6
    let (md_lower, mut upper_cols) = mini_deck_walls(&mut ids, &FOOTPRINT, &[0, 1, 2, 6], &[]);
    lower_cols.extend(md_lower);
    // Sloped edge 2 right of concentric orbit exit so zero ball perches flat on ny=0.10 (no bowl at x=0.28)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.268, 0.092), (0.39, 0.074), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.39, 0.074), (0.50, 0.10), 0.0045, ColliderKind::Wall));
    // Concentric upper-left corner wall r = 0.375 around (0.495, 0.485) -> 0.086 W clear lane around arch!
    let arch_c = Vec2::new(0.495, 0.485);
    let r_in = 0.375f32;
    let a0 = core::f32::consts::PI + 0.14; // near (0.12, 0.215)
    let a1 = 1.5 * core::f32::consts::PI - 0.65; // near (0.27, 0.10)
    let mut prev = arch_c + Vec2::from_angle(a0) * r_in;
    // Connect left orbit guide top (0.105, 0.215) smoothly to concentric arc start
    lower_cols.push(Collider::new(ids.col(), Deck::Lower, Shape::Segment { a: n_to_world(0.105, 0.215), b: prev, thick: 0.0045 }, ColliderKind::Wall));
    for i in 1..=6 {
        let a = a0 + (a1 - a0) * (i as f32 / 6.0);
        let cur = arch_c + Vec2::from_angle(a) * r_in;
        lower_cols.push(Collider::new(ids.col(), Deck::Lower, Shape::Segment { a: prev, b: cur, thick: 0.0045 }, ColliderKind::Wall));
        prev = cur;
    }
    lower_cols.push(Collider::new(ids.col(), Deck::Lower, Shape::Segment { a: prev, b: n_to_world(0.268, 0.092), thick: 0.0045 }, ColliderKind::Wall));
    // Close front under-wall except Plasma Ramp L chute opening (0.24..0.34)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.105, 0.40), (0.24, 0.40), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.34, 0.40), (0.50, 0.40), 0.0045, ColliderKind::Wall));

    // Plasma Ramp L sealed chute joining Mezzanine front wall seamlessly at ny = 0.40
    let chute_l = ramp_mouth(
        &mut ids,
        &mut lower_cols,
        &mut lower_sens,
        (0.24, 0.45),
        (0.34, 0.45),
        0.05,
        ramp_l_id,
        None,
        true,
    );
    // Plasma Ramp R sealed chute (freestanding, solid rubber backstop at ny = 0.39)
    let chute_r = ramp_mouth(
        &mut ids,
        &mut lower_cols,
        &mut lower_sens,
        (0.68, 0.44),
        (0.78, 0.44),
        0.05,
        ramp_r_id,
        None,
        true,
    );

    // Single-slope shed roof sealing Plasma Ramp R backstop cleanly from right orbit wall x=0.795 down-left to spinner lane right wall (0.66, 0.30)
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.795, 0.24), (0.66, 0.30), 0.0045, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.66, 0.30), (0.68, 0.39), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.78, 0.39), (0.795, 0.39), 0.0045, ColliderKind::Wall));
    // Centre Plasma Spinner lane (x = 0.58..0.66, ny = 0.30..0.48), open top so arch/deflected balls feed Overdrive Scoop!
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.58, 0.30), (0.58, 0.48), 0.004, ColliderKind::Wall));
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.66, 0.30), (0.66, 0.48), 0.004, ColliderKind::Wall));
    // Small sloped cap bridging narrow 0.56..0.58 seam from Mezzanine edge straight into spinner lane
    lower_cols.push(seg(&mut ids, Deck::Lower, (0.56, 0.27), (0.58, 0.30), 0.004, ColliderKind::Wall));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.58, 0.48), 0.006, ColliderKind::Rubber));
    lower_cols.push(post(&mut ids, Deck::Lower, (0.66, 0.48), 0.006, ColliderKind::Rubber));

    let centre_spinner_id = ids.sen();
    lower_sens.push(Sensor::new(
        centre_spinner_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.585, 0.44),
            b: n_to_world(0.655, 0.44),
            thick: 0.010,
        },
        SensorKind::Spinner {
            angle: 0.0,
            ang_vel: 0.0,
            half_turns_accum: 0.0,
            dir: Vec2::new(0.0, -1.0),
        },
    ));

    // Overdrive scoop (lower hole) at (0.620, 0.335), kicks toward left flipper!
    let overdrive_hole = ids.hole();
    lower_holes.push(
        Hole::new(
            overdrive_hole,
            Deck::Lower,
            n_to_world(0.620, 0.335),
            0.030,
            Vec2::new(-0.06, 1.75),
        )
        .with_v_cap(2.4),
    );

    // Right orbit Turbine spinner at (0.840, 0.300)
    let turbine_spinner_id = ids.sen();
    lower_sens.push(Sensor::new(
        turbine_spinner_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.802, 0.300),
            b: n_to_world(0.878, 0.300),
            thick: 0.010,
        },
        SensorKind::Spinner {
            angle: 0.0,
            ang_vel: 0.0,
            half_turns_accum: 0.0,
            dir: Vec2::new(0.0, -1.0),
        },
    ));

    // Core-lit rollover at orbit top (0.30, 0.04) — skill shot!
    let skill_ro = ids.sen();
    lower_sens.push(Sensor::new(
        skill_ro,
        Deck::Lower,
        Shape::Circle {
            c: n_to_world(0.30, 0.058),
            r: 0.022,
        },
        SensorKind::Rollover,
    ));

    // Capacitor 4-bank along segment (0.10, 0.56) -> (0.25, 0.655), facing up-right
    let mut cap_standups = Vec::new();
    let cap_a = n_to_world(0.10, 0.56);
    let cap_b = n_to_world(0.25, 0.655);
    let cap_dir = (cap_b - cap_a).normalized();
    let cap_len = (cap_b - cap_a).len();
    let back_off = cap_dir.perp_right() * 0.012;
    lower_cols.push(Collider::new(
        ids.col(),
        Deck::Lower,
        Shape::Segment { a: cap_a + back_off, b: cap_b + back_off, thick: 0.005 },
        ColliderKind::Wall,
    ));
    for i in 0..4 {
        let t0 = (i as f32 + 0.12) / 4.0;
        let t1 = (i as f32 + 0.88) / 4.0;
        let sa = cap_a + cap_dir * (cap_len * t0);
        let sb = cap_a + cap_dir * (cap_len * t1);
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment { a: sa, b: sb, thick: 0.006 },
            ColliderKind::Standup { tag: i as u8 },
        ));
        cap_standups.push(cid);
    }

    // Bonus X standup target bank on upper-right wall facing left (v0.4.1)
    let bonus_x_ys = [0.495f32, 0.540, 0.585];
    let mut bonus_standups = Vec::new();
    for (i, &by) in bonus_x_ys.iter().enumerate() {
        let cid = ids.col();
        lower_cols.push(Collider::new(
            cid,
            Deck::Lower,
            Shape::Segment {
                a: n_to_world(0.870, by - 0.017),
                b: n_to_world(0.870, by + 0.017),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: 30 + i as u8 },
        ));
        bonus_standups.push(cid);
    }

    // Left kickback in left outlane (0.070, 0.900)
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

    // Upper Deck: Reactor Mezzanine hardware
    let mut upper_fls = Vec::new();
    let mut upper_sens = Vec::new();
    let mut upper_holes = Vec::new();

    // Opposing upper flippers, len 0.085, tip gap 0.070 W
    upper_fls.push(Flipper::new(
        ids.fl(),
        Deck::Upper,
        Side::Left,
        n_to_world(0.170, 0.365),
        0.085,
        0.018,
        0.010,
        28.0 * deg,
        -22.0 * deg,
    ));
    upper_fls.push(Flipper::new(
        ids.fl(),
        Deck::Upper,
        Side::Right,
        n_to_world(0.410, 0.365),
        0.085,
        0.018,
        0.010,
        152.0 * deg,
        202.0 * deg,
    ));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.06, 0.30), (0.155, 0.352), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.53, 0.32), (0.425, 0.352), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.155, 0.378), (0.245, 0.395), 0.004, ColliderKind::Wall));
    upper_cols.push(seg(&mut ids, Deck::Upper, (0.425, 0.378), (0.335, 0.395), 0.004, ColliderKind::Wall));

    // Mezzanine upper drain -> mezz_return
    let udrain_id = ids.sen();
    upper_sens.push(Sensor::new(
        udrain_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.25, 0.395),
            b: n_to_world(0.33, 0.395),
            thick: 0.014,
        },
        SensorKind::UpperDrain { return_path: mezz_return_id },
    ));

    // Reactor Core standup tag 1 at (0.300, 0.170) + Moving Shield (0.22,0.252) <-> (0.38,0.252), period 3.2s
    let core_col = ids.col();
    upper_cols.push(Collider::new(
        core_col,
        Deck::Upper,
        Shape::Circle { c: n_to_world(0.300, 0.170), r: 0.036 },
        ColliderKind::Bumper,
    ));
    let shield_id = ids.col();
    upper_cols.push(Collider::new(
        shield_id,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(0.25, 0.252),
            b: n_to_world(0.35, 0.252),
            thick: 0.008,
        },
        ColliderKind::MovingShield {
            path: [n_to_world(0.22, 0.252), n_to_world(0.38, 0.252)],
            period: 3.2,
            phase: 0.0,
            half_len: 0.050,
            thick: 0.008,
        },
    ));

    // Core Lock scoop (upper hole) at (0.120, 0.165)
    let core_lock_hole = ids.hole();
    upper_holes.push(
        Hole::new(
            core_lock_hole,
            Deck::Upper,
            n_to_world(0.120, 0.165),
            0.030,
            Vec2::new(0.60, 0.90),
        )
        .with_v_cap(1.95),
    );

    // One-way wire gate at Plasma Ramp R exit onto Mezzanine (v0.4.1)
    let ramp_r_exit_gate = wire_gate(&mut ids, &mut upper_cols, Deck::Upper, (0.440, 0.108), (0.422, 0.190), Vec2::new(-0.97, 0.24));

    // 3 Upper Deck Plasma Bonus Targets flanking Reactor Core (v0.4.1)
    let plasma_bonus_specs: [((f32, f32), (f32, f32)); 3] = [
        ((0.198, 0.148), (0.218, 0.184)),
        ((0.278, 0.114), (0.322, 0.114)),
        ((0.078, 0.215), (0.078, 0.255)),
    ];
    let mut bonus_upper_targets = Vec::new();
    for (i, &(a, b)) in plasma_bonus_specs.iter().enumerate() {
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

    // Coolant standups x2 facing left at (0.535, 0.22) and (0.535, 0.28)
    let mut upper_standups = Vec::new();
    for (i, &cy) in [0.22, 0.28].iter().enumerate() {
        let cid = ids.col();
        upper_cols.push(Collider::new(
            cid,
            Deck::Upper,
            Shape::Segment {
                a: n_to_world(0.535, cy - 0.022),
                b: n_to_world(0.535, cy + 0.022),
                thick: 0.006,
            },
            ColliderKind::Standup { tag: 10 + i as u8 },
        ));
        upper_standups.push(cid);
    }

    let gates = vec![cab.shooter_gate_id, r_arch_gate, coolant_gate, ramp_r_exit_gate];

    // Inserts & guiding arrows
    let cyan = hex_rgb(0x00F0FF);
    let amber = hex_rgb(0xFFB800);
    let mut inserts = shared_inserts(cyan, amber);
    inserts.extend([
        InsertDef { id: INSERT_ARROW_L_ORBIT, deck: Deck::Lower, nx: 0.072, ny: 0.56, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: cyan },
        InsertDef { id: INSERT_ARROW_R_ORBIT, deck: Deck::Lower, nx: 0.835, ny: 0.52, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: cyan },
        InsertDef { id: INSERT_ARROW_RAMP_1, deck: Deck::Lower, nx: 0.29, ny: 0.51, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: amber },
        InsertDef { id: INSERT_ARROW_RAMP_2, deck: Deck::Lower, nx: 0.73, ny: 0.50, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: amber },
        InsertDef { id: INSERT_ARROW_SCOOP, deck: Deck::Lower, nx: 0.62, ny: 0.505, radius: 0.022, rot: 0.0, shape: InsertShape::ArrowUp, color: cyan },
        InsertDef { id: INSERT_ARROW_HERO, deck: Deck::Upper, nx: 0.30, ny: 0.28, radius: 0.024, rot: 0.0, shape: InsertShape::ArrowUp, color: cyan },
        InsertDef { id: INSERT_CORE_LOCK, deck: Deck::Upper, nx: 0.12, ny: 0.165, radius: 0.042, rot: 0.0, shape: InsertShape::Ring, color: amber },
        InsertDef { id: INSERT_COOLANT_1, deck: Deck::Upper, nx: 0.50, ny: 0.22, radius: 0.016, rot: 0.0, shape: InsertShape::Diamond, color: cyan },
        InsertDef { id: INSERT_COOLANT_2, deck: Deck::Upper, nx: 0.50, ny: 0.28, radius: 0.016, rot: 0.0, shape: InsertShape::Diamond, color: cyan },
        InsertDef { id: INSERT_OVERDRIVE, deck: Deck::Lower, nx: 0.62, ny: 0.335, radius: 0.042, rot: 0.0, shape: InsertShape::Ring, color: amber },
        InsertDef { id: INSERT_CORE_RING, deck: Deck::Upper, nx: 0.30, ny: 0.170, radius: 0.052, rot: 0.0, shape: InsertShape::Ring, color: cyan },
        InsertDef { id: INSERT_KICKBACK, deck: Deck::Lower, nx: 0.072, ny: 0.835, radius: 0.018, rot: 0.0, shape: InsertShape::ArrowUp, color: hex_rgb(0xFF453A) },
    ]);
    for i in 0..4 {
        let t = (i as f32 + 0.5) / 4.0;
        let p = cap_a.lerp(cap_b, t);
        let n_in = cap_dir.perp_left();
        let ip = p + n_in * 0.032;
        inserts.push(InsertDef {
            id: INSERT_CAP_BASE + i as u8,
            deck: Deck::Lower,
            nx: ip.x,
            ny: ip.y * 0.5,
            radius: 0.016,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: amber,
        });
    }
    let plasma_hi = hex_rgb(0x64FFB8);
    for (i, &lx) in coolant_xs.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_COOLANT_LANE_BASE + i as u8,
            deck: Deck::Lower,
            nx: lx,
            ny: 0.056,
            radius: 0.018,
            rot: 0.0,
            shape: InsertShape::Circle,
            color: cyan,
        });
    }
    for (i, &(a, b)) in plasma_bonus_specs.iter().enumerate() {
        let mx = 0.5 * (a.0 + b.0);
        let my = 0.5 * (a.1 + b.1);
        inserts.push(InsertDef {
            id: INSERT_PLASMA_BONUS_BASE + i as u8,
            deck: Deck::Upper,
            nx: if i == 2 { mx + 0.024 } else { mx },
            ny: if i == 2 { my } else { my + 0.016 },
            radius: 0.014,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: plasma_hi,
        });
    }
    for (i, &by) in bonus_x_ys.iter().enumerate() {
        inserts.push(InsertDef {
            id: INSERT_BONUS_X_BASE + i as u8,
            deck: Deck::Lower,
            nx: 0.838,
            ny: by,
            radius: 0.016,
            rot: 0.0,
            shape: InsertShape::Diamond,
            color: amber,
        });
    }

    let mut props = vec![
        PropDef {
            kind: PropKind::PlasmaTurbine,
            deck: Deck::Lower,
            nx: 0.62,
            ny: 0.44,
            z_off: 0.026,
            rot: 0.0,
            scale: 0.72,
            insert_id: 0,
            collider_id: None,
            sensor_id: Some(centre_spinner_id),
            hole_id: None,
            light: Some(LightSpec { color: cyan, intensity: 1.8, radius: 0.32, height_offset: 0.06 }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::SpinnerBlade,
            deck: Deck::Lower,
            nx: 0.840,
            ny: 0.300,
            z_off: 0.026,
            rot: 0.0,
            scale: 0.72,
            insert_id: 0,
            collider_id: None,
            sensor_id: Some(turbine_spinner_id),
            hole_id: None,
            light: None,
            idx: 1,
        },
        PropDef {
            kind: PropKind::OverdriveScoop,
            deck: Deck::Lower,
            nx: 0.620,
            ny: 0.335,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_OVERDRIVE,
            collider_id: None,
            sensor_id: None,
            hole_id: Some(overdrive_hole),
            light: Some(LightSpec { color: amber, intensity: 1.8, radius: 0.30, height_offset: 0.05 }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::ReactorCore,
            deck: Deck::Upper,
            nx: 0.300,
            ny: 0.170,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_CORE_RING,
            collider_id: Some(core_col),
            sensor_id: None,
            hole_id: None,
            light: Some(LightSpec { color: cyan, intensity: 3.4, radius: 0.55, height_offset: 0.09 }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::ArmorShield,
            deck: Deck::Upper,
            nx: 0.300,
            ny: 0.252,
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
            kind: PropKind::VentHoleCup,
            deck: Deck::Upper,
            nx: 0.120,
            ny: 0.165,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_CORE_LOCK,
            collider_id: None,
            sensor_id: None,
            hole_id: Some(core_lock_hole),
            light: Some(LightSpec { color: amber, intensity: 1.6, radius: 0.28, height_offset: 0.05 }),
            idx: 0,
        },
        PropDef {
            kind: PropKind::KickbackPost,
            deck: Deck::Lower,
            nx: 0.072,
            ny: 0.900,
            z_off: 0.0,
            rot: 0.0,
            scale: 1.0,
            insert_id: INSERT_KICKBACK,
            collider_id: None,
            sensor_id: Some(kb_sen),
            hole_id: None,
            light: None,
            idx: 0,
        },
    ];
    for (i, &cy) in [0.22, 0.28].iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::HazardStandup,
            deck: Deck::Upper,
            nx: 0.535,
            ny: cy,
            z_off: 0.0,
            rot: -core::f32::consts::FRAC_PI_2,
            scale: 0.85,
            insert_id: INSERT_COOLANT_1 + i as u8,
            collider_id: Some(upper_standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    let cap_ang = cap_dir.y.atan2(cap_dir.x);
    for (i, &cid) in cap_standups.iter().enumerate() {
        let p = cap_a.lerp(cap_b, (i as f32 + 0.5) / 4.0);
        props.push(PropDef {
            kind: PropKind::HazardStandup,
            deck: Deck::Lower,
            nx: p.x,
            ny: p.y * 0.5,
            z_off: 0.0,
            rot: -cap_ang,
            scale: 0.85,
            insert_id: INSERT_CAP_BASE + i as u8,
            collider_id: Some(cid),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 2 + i as u8,
        });
    }
    for (i, &lx) in coolant_xs.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::LeafRollover,
            deck: Deck::Lower,
            nx: lx,
            ny: 0.056,
            z_off: 0.0,
            rot: 0.0,
            scale: 0.90,
            insert_id: INSERT_COOLANT_LANE_BASE + i as u8,
            collider_id: None,
            sensor_id: Some(bonus_rollovers[i]),
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &(a, b)) in plasma_bonus_specs.iter().enumerate() {
        let rot = (-(b.1 - a.1) * 2.0).atan2(b.0 - a.0);
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Upper,
            nx: 0.5 * (a.0 + b.0),
            ny: 0.5 * (a.1 + b.1),
            z_off: 0.0,
            rot,
            scale: 0.85,
            insert_id: INSERT_PLASMA_BONUS_BASE + i as u8,
            collider_id: Some(bonus_upper_targets[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: i as u8,
        });
    }
    for (i, &by) in bonus_x_ys.iter().enumerate() {
        props.push(PropDef {
            kind: PropKind::BonusStandup,
            deck: Deck::Lower,
            nx: 0.870,
            ny: by,
            z_off: 0.0,
            rot: -core::f32::consts::FRAC_PI_2,
            scale: 0.85,
            insert_id: INSERT_BONUS_X_BASE + i as u8,
            collider_id: Some(bonus_standups[i]),
            sensor_id: None,
            hole_id: None,
            light: None,
            idx: 3 + i as u8,
        });
    }

    let shots = vec![
        ShotDef { name: "left_orbit", kind: ShotTarget::Sensor(l_orb) },
        ShotDef { name: "right_orbit", kind: ShotTarget::Sensor(r_orb) },
        ShotDef { name: "plasma_ramp_l", kind: ShotTarget::Sensor(chute_l.sensor_id) },
        ShotDef { name: "plasma_ramp_r", kind: ShotTarget::Sensor(chute_r.sensor_id) },
        ShotDef { name: "centre_spinner", kind: ShotTarget::Sensor(centre_spinner_id) },
        ShotDef { name: "overdrive_scoop", kind: ShotTarget::Hole(overdrive_hole) },
        ShotDef { name: "mezz_entry", kind: ShotTarget::UpperDeckEntry },
        ShotDef { name: "mezz_flippers", kind: ShotTarget::UpperFlipperHit },
        ShotDef { name: "reactor_core", kind: ShotTarget::Collider(core_col) },
        ShotDef { name: "core_lock", kind: ShotTarget::Hole(core_lock_hole) },
        ShotDef { name: "coolant_standups", kind: ShotTarget::AnyCollider(upper_standups.clone()) },
        ShotDef { name: "capacitor_bank", kind: ShotTarget::AnyCollider(cap_standups.clone()) },
        ShotDef { name: "slingshots", kind: ShotTarget::AnyCollider(cab.sling_ids.clone()) },
        ShotDef { name: "coolant_lanes", kind: ShotTarget::AnySensor(bonus_rollovers.clone()) },
        ShotDef { name: "plasma_bonus_targets", kind: ShotTarget::AnyCollider(bonus_upper_targets.clone()) },
        ShotDef { name: "bonus_x_bank", kind: ShotTarget::AnyCollider(bonus_standups.clone()) },
    ];

    TableDef {
        id: TableId::OrbitalFoundry,
        name: "Orbital Foundry",
        subtitle: "Brushed Steel & Plasma Core",
        rules: RulesId::Foundry,
        brass_cabinet: false,
        upper_gravity: GRAVITY_UPPER,
        upper_extra_pitch_deg: 0.0,
        upper_post_style: PostStyle::HexChrome,
        footprint: FOOTPRINT.to_vec(),
        under_lanes: vec![
            ((0.02, 0.08), (0.120, 0.44)),
            ((0.115, 0.08), (0.145, 0.175)),
            ((0.145, 0.08), (0.175, 0.145)),
            ((0.175, 0.08), (0.210, 0.120)),
            ((0.210, 0.08), (0.250, 0.1005)),
        ],
        chutes: vec![chute_l.clone(), chute_r.clone()],
        shots,
        art: ArtSpec {
            seed: 0x0B17_F00D,
            palette: Palette {
                primary: hex_rgb(0x121720),
                secondary: hex_rgb(0x1E2633),
                accent: cyan,
                glow: amber,
                stone_or_dark: hex_rgb(0x080A0F),
                upper_tint: [0.08, 0.24, 0.34, 0.08],
                rim_glow: cyan,
                rail_metal: [0.88, 0.93, 0.99],
                rail_rough: 0.14,
            },
            inserts,
            gi_color_dark: [0.72, 0.90, 1.0],
            gi_color_light: [0.95, 0.97, 1.0],
            accent_hex: "#00F0FF",
            card_colors: ["#121720", "#00F0FF", "#FFB800"],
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
            MajorShotRef { sensor: chute_l.sensor_id, side_tag: 1 },
            MajorShotRef { sensor: chute_r.sensor_id, side_tag: 2 },
            MajorShotRef { sensor: l_orb, side_tag: 1 },
            MajorShotRef { sensor: r_orb, side_tag: 2 },
        ],
        handles: TableHandles {
            drain_sensor: cab.drain_sensor,
            upper_drain_sensor: udrain_id,
            plunger_gate_sensor: cab.plunger_gate_sensor,
            left_orbit_sensor: l_orb,
            right_orbit_sensor: r_orb,
            centre_return_path: mezz_return_id,
            drop_targets: Vec::new(),
            bumpers: vec![],
            upper_bumpers: vec![core_col],
            standups: cap_standups,
            upper_standups,
            slings: cab.sling_ids,
            rollovers: vec![skill_ro],
            ramp_sensors: vec![chute_l.sensor_id, chute_r.sensor_id],
            spinner_sensor: Some(centre_spinner_id),
            orbit_spinner_sensor: Some(turbine_spinner_id),
            kickback_sensor: Some(kb_sen),
            diverter_sensor: None,
            primary_hole: Some(core_lock_hole),
            lower_hole: Some(overdrive_hole),
            drop_hole: None,
            vuk_hole: None,
            shield_collider: Some(shield_id),
            core_collider: Some(core_col),
            kiuas_toy_collider: None,
            vault_door_collider: None,
            captive_collider: None,
            vari_collider: None,
            cart_lane_sensor: None,
            beacon_sensor: None,
            bonus_standups,
            bonus_rollovers,
            bonus_upper_targets,
            bonus_upper_lane: None,
            gates,
            skill_rollover_sensor: Some(skill_ro),
        },
    }
}
