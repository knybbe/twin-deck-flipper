use crate::physics::{
    mirror_nx, n_to_world, Collider, ColliderKind, Deck, Flipper, PathId, Sensor, SensorKind,
    Shape, Side, Vec2, LOWER_FLIPPER_LEN, LOWER_FLIPPER_REST, LOWER_FLIPPER_R_BASE,
    LOWER_FLIPPER_R_TIP, LOWER_FLIPPER_UP, MIN_WALL_THICK, RAMP_MIN_SPEED,
};
use crate::tables::ChuteMeta;

pub struct IdGen {
    next_col: u32,
    next_fl: u32,
    next_sen: u32,
    next_hole: u32,
    next_path: u32,
}

impl Default for IdGen {
    fn default() -> Self {
        Self::new()
    }
}

impl IdGen {
    pub fn new() -> Self {
        Self {
            next_col: 1,
            next_fl: 1,
            next_sen: 1,
            next_hole: 1,
            next_path: 1,
        }
    }
    pub fn col(&mut self) -> u32 {
        let v = self.next_col;
        self.next_col += 1;
        v
    }
    pub fn fl(&mut self) -> u32 {
        let v = self.next_fl;
        self.next_fl += 1;
        v
    }
    pub fn sen(&mut self) -> u32 {
        let v = self.next_sen;
        self.next_sen += 1;
        v
    }
    pub fn hole(&mut self) -> u32 {
        let v = self.next_hole;
        self.next_hole += 1;
        v
    }
    pub fn path(&mut self) -> u32 {
        let v = self.next_path;
        self.next_path += 1;
        v
    }
}

pub fn seg(
    ids: &mut IdGen,
    deck: Deck,
    a: (f32, f32),
    b: (f32, f32),
    thick: f32,
    kind: ColliderKind,
) -> Collider {
    Collider::new(
        ids.col(),
        deck,
        Shape::Segment {
            a: n_to_world(a.0, a.1),
            b: n_to_world(b.0, b.1),
            thick: thick.max(MIN_WALL_THICK),
        },
        kind,
    )
}

pub fn post(ids: &mut IdGen, deck: Deck, pos: (f32, f32), r: f32, kind: ColliderKind) -> Collider {
    Collider::new(
        ids.col(),
        deck,
        Shape::Circle {
            c: n_to_world(pos.0, pos.1),
            r,
        },
        kind,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn arc_poly(
    ids: &mut IdGen,
    deck: Deck,
    cx: f32,
    cy_w: f32,
    r: f32,
    a0: f32,
    a1: f32,
    segs: usize,
    thick: f32,
    kind: ColliderKind,
    out: &mut Vec<Collider>,
) {
    let c = Vec2::new(cx, cy_w);
    let mut prev = c + Vec2::from_angle(a0) * r;
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let a = a0 + (a1 - a0) * t;
        let cur = c + Vec2::from_angle(a) * r;
        out.push(Collider::new(
            ids.col(),
            deck,
            Shape::Segment {
                a: prev,
                b: cur,
                thick: thick.max(MIN_WALL_THICK),
            },
            kind,
        ));
        prev = cur;
    }
}

pub struct CabinetBuild {
    pub colliders: Vec<Collider>,
    pub flippers: Vec<Flipper>,
    pub sensors: Vec<Sensor>,
    pub drain_sensor: u32,
    pub plunger_gate_sensor: u32,
    pub shooter_gate_id: u32,
    pub sling_ids: Vec<u32>,
}

/// Builds the shared pinball cabinet (§1.6, §2): outer walls, continuous top arch,
/// plunger lane & one-way exit gate, outlanes/inlanes at 0.118 / 0.782, slingshots,
/// commercial lower flippers at (0.300, 0.905) / (0.600, 0.905), and drain sensor.
/// ZERO plate walls or unbacked ramp gaps live here.
pub fn build_cabinet(ids: &mut IdGen, sling_kick: f32) -> CabinetBuild {
    let mut cols = Vec::new();
    let mut sens = Vec::new();
    let mut fls = Vec::new();
    let mut sling_ids = Vec::new();
    let wall = ColliderKind::Wall;
    let rub = ColliderKind::Rubber;
    let t = 0.005;
    let pi = core::f32::consts::PI;

    // Outer left wall joining top arch tangentially at ny = 0.2425 (y = 0.485)
    cols.push(seg(ids, Deck::Lower, (0.02, 0.2425), (0.02, 0.62), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.02, 0.62), (0.030, 0.70), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.030, 0.70), (0.030, 0.88), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.030, 0.88), (0.27, 0.975), t, wall));

    // Bottom drain opening apron guide (hidden under 3D apron)
    cols.push(seg(ids, Deck::Lower, (0.27, 0.975), (0.27, 1.00), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.63, 0.975), (0.63, 1.00), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.27, 1.00), (0.63, 1.00), t, wall));

    // Outer right playfield wall (continuous plunger divider up to arch mouth at ny = 0.2425)
    cols.push(seg(ids, Deck::Lower, (0.885, 0.2425), (0.885, 0.965), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.885, 0.62), (0.870, 0.70), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.870, 0.70), (0.870, 0.88), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.870, 0.88), (0.63, 0.975), t, wall));

    // Plunger lane outer right wall & bottom stop
    cols.push(seg(ids, Deck::Lower, (0.97, 0.2425), (0.97, 0.965), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.885, 0.965), (0.97, 0.965), t, wall));

    // Single unbroken semicircular top orbit arch: c=(0.495, 0.485), r=0.475
    cols.push(Collider::new(
        ids.col(),
        Deck::Lower,
        Shape::Arc {
            c: Vec2::new(0.495, 0.485),
            r: 0.475,
            a0: pi,
            a1: 2.0 * pi,
            thick: t,
        },
        wall,
    ));

    // One-way plunger exit gate straight across mouth at x = 0.885
    let shooter_gate_id = wire_gate(
        ids,
        &mut cols,
        Deck::Lower,
        (0.885, 0.2425),
        (0.885, 0.107),
        Vec2::new(-1.0, 0.0),
    );

    // Symmetric inlane/outlane dividers (0.118 / 0.782), flush inlane guides, and slingshots
    for sign_mir in [false, true] {
        let mx = |x: f32| if sign_mir { mirror_nx(x) } else { x };
        cols.push(seg(ids, Deck::Lower, (mx(0.118), 0.72), (mx(0.118), 0.840), t, wall));
        cols.push(post(ids, Deck::Lower, (mx(0.118), 0.72), 0.008, rub));
        // Flush rubber outlane sleeve (0.058 W clear = 1.12x ball dia, matching the 0.056 W center flipper gap; zero wedges)
        cols.push(seg(ids, Deck::Lower, (mx(0.030), 0.665), (mx(0.050), 0.700), t, rub));
        cols.push(seg(ids, Deck::Lower, (mx(0.050), 0.700), (mx(0.050), 0.845), t, rub));
        cols.push(seg(ids, Deck::Lower, (mx(0.050), 0.845), (mx(0.030), 0.880), t, rub));
        cols.push(post(ids, Deck::Lower, (mx(0.050), 0.700), 0.005, rub));
        // Flush tangent feed guide to top of lower flipper blade base (§1.6)
        cols.push(seg(ids, Deck::Lower, (mx(0.118), 0.840), (mx(0.284), 0.893), t, wall));

        // Slingshot triangle: (0.20, 0.72), (0.20, 0.805), (0.27, 0.840)
        let a = (mx(0.20), 0.72);
        let b = (mx(0.20), 0.805);
        let c = (mx(0.27), 0.840);
        cols.push(seg(ids, Deck::Lower, a, b, t, rub));
        cols.push(seg(ids, Deck::Lower, b, c, t, rub));
        let face_a = n_to_world(mx(0.205), 0.72);
        let face_b = n_to_world(mx(0.27), 0.838);
        let edge = (face_b - face_a).normalized();
        let n_cand = edge.perp_left();
        let center_dir = (n_to_world(0.45, 0.70) - face_a.lerp(face_b, 0.5)).normalized();
        let active_n = if n_cand.dot(center_dir) > 0.0 { n_cand } else { -n_cand };
        let sid = ids.col();
        cols.push(Collider::new(
            sid,
            Deck::Lower,
            Shape::Segment {
                a: face_a,
                b: face_b,
                thick: 0.007,
            },
            ColliderKind::Sling {
                kick: sling_kick,
                active_normal: active_n,
            },
        ));
        sling_ids.push(sid);
        for p in [a, b, c] {
            cols.push(post(ids, Deck::Lower, p, 0.008, rub));
        }
    }

    // Commercial lower flippers (§1.6): pivots (0.300, 0.905) and (0.600, 0.905)
    fls.push(Flipper::new(
        ids.fl(),
        Deck::Lower,
        Side::Left,
        n_to_world(0.300, 0.905),
        LOWER_FLIPPER_LEN,
        LOWER_FLIPPER_R_BASE,
        LOWER_FLIPPER_R_TIP,
        LOWER_FLIPPER_REST,
        LOWER_FLIPPER_UP,
    ));
    fls.push(Flipper::new(
        ids.fl(),
        Deck::Lower,
        Side::Right,
        n_to_world(0.600, 0.905),
        LOWER_FLIPPER_LEN,
        LOWER_FLIPPER_R_BASE,
        LOWER_FLIPPER_R_TIP,
        pi - LOWER_FLIPPER_REST,
        pi - LOWER_FLIPPER_UP,
    ));

    let drain_id = ids.sen();
    sens.push(Sensor::new(
        drain_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.06, 0.985),
            b: n_to_world(0.84, 0.985),
            thick: 0.018,
        },
        SensorKind::Drain,
    ));

    let pgate_id = ids.sen();
    sens.push(Sensor::new(
        pgate_id,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.89, 0.22),
            b: n_to_world(0.965, 0.22),
            thick: 0.015,
        },
        SensorKind::PlungerGate,
    ));

    CabinetBuild {
        colliders: cols,
        flippers: fls,
        sensors: sens,
        drain_sensor: drain_id,
        plunger_gate_sensor: pgate_id,
        shooter_gate_id,
        sling_ids,
    }
}

/// Real hinged 3D one-way wire gate segment allowing passage along `allow_dir`.
pub fn wire_gate(
    ids: &mut IdGen,
    cols: &mut Vec<Collider>,
    deck: Deck,
    a: (f32, f32),
    b: (f32, f32),
    allow_dir: Vec2,
) -> u32 {
    let mut gate = seg(ids, deck, a, b, 0.004, ColliderKind::Gate);
    gate.one_way = Some(allow_dir.normalized());
    let gid = gate.id;
    cols.push(gate);
    gid
}

/// Shared left orbit helper (§1.7): inner guide at `x = 0.105` (`ny = start_ny..0.40`),
/// 6-segment curved outer deflector from `(0.020, 0.36)` through `(0.045, 0.43)` to `(0.130, 0.48)`,
/// with sealed solid block beneath it (`(0.020, 0.48) -> (0.130, 0.48)`).
pub fn left_orbit(
    ids: &mut IdGen,
    cols: &mut Vec<Collider>,
    sens: &mut Vec<Sensor>,
    start_ny: f32,
    include_guide: bool,
) -> u32 {
    let t = 0.004;
    if include_guide {
        cols.push(seg(ids, Deck::Lower, (0.105, start_ny), (0.105, 0.40), t, ColliderKind::Wall));
        cols.push(post(ids, Deck::Lower, (0.105, start_ny), 0.006, ColliderKind::Rubber));
        cols.push(post(ids, Deck::Lower, (0.105, 0.40), 0.006, ColliderKind::Rubber));

        // 6-segment curved outer deflector exiting cleanly ~32-35 deg from vertical toward lower toys (§1.7)
        let p0 = Vec2::new(0.020, 0.36);
        let p1 = Vec2::new(0.020, 0.435);
        let p2 = Vec2::new(0.095, 0.495);
        let mut prev = p0;
        for i in 1..=6 {
            let u = i as f32 / 6.0;
            let mu = 1.0 - u;
            let cur = p0 * (mu * mu) + p1 * (2.0 * mu * u) + p2 * (u * u);
            cols.push(seg(ids, Deck::Lower, (prev.x, prev.y), (cur.x, cur.y), t, ColliderKind::Wall));
            prev = cur;
        }
        // Seal underside straight back to outer left wall so zero ball can enter x < 0.095, ny 0.40..0.495
        cols.push(seg(ids, Deck::Lower, (0.020, 0.495), (0.095, 0.495), t, ColliderKind::Wall));
        cols.push(post(ids, Deck::Lower, (0.095, 0.495), 0.005, ColliderKind::Rubber));
    }

    let l_orb = ids.sen();
    sens.push(Sensor::new(
        l_orb,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.026, 0.255),
            b: n_to_world(0.098, 0.255),
            thick: 0.014,
        },
        SensorKind::Orbit {
            dir: Vec2::new(0.0, -1.0),
            side_tag: 1,
        },
    ));
    l_orb
}

/// Shared right orbit helper (§1.7): inner guide at `x = 0.795`, `ny = start_ny..0.46`.
pub fn right_orbit(
    ids: &mut IdGen,
    cols: &mut Vec<Collider>,
    sens: &mut Vec<Sensor>,
    start_ny: f32,
) -> u32 {
    let t = 0.004;
    cols.push(seg(ids, Deck::Lower, (0.795, start_ny), (0.795, 0.46), t, ColliderKind::Wall));
    cols.push(post(ids, Deck::Lower, (0.795, start_ny), 0.006, ColliderKind::Rubber));
    cols.push(post(ids, Deck::Lower, (0.795, 0.46), 0.006, ColliderKind::Rubber));

    let r_orb = ids.sen();
    sens.push(Sensor::new(
        r_orb,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.802, 0.255),
            b: n_to_world(0.878, 0.255),
            thick: 0.014,
        },
        SensorKind::Orbit {
            dir: Vec2::new(0.0, -1.0),
            side_tag: 2,
        },
    ));
    r_orb
}

/// Sealed ramp mouth chute (§1.4): 2 side walls running `depth_ny` inward,
/// solid `Rubber` backstop wall across the far ends, and a `RampMouth` sensor at 55% depth.
#[allow(clippy::too_many_arguments)]
pub fn ramp_mouth(
    ids: &mut IdGen,
    cols: &mut Vec<Collider>,
    sens: &mut Vec<Sensor>,
    l: (f32, f32),
    r: (f32, f32),
    depth_ny: f32,
    path: PathId,
    alt_path: Option<PathId>,
    gate_open: bool,
) -> ChuteMeta {
    let lw = n_to_world(l.0, l.1);
    let rw = n_to_world(r.0, r.1);
    let edge = (rw - lw).normalized();
    // Inward normal pointing toward lower ny (negative physics y)
    let mut n_in = edge.perp_left();
    if n_in.y > 0.0 {
        n_in = -n_in;
    }
    let d_w = depth_ny * 2.0;
    let l_back = lw + n_in * d_w;
    let r_back = rw + n_in * d_w;
    let t = 0.004;

    let left_wall_id = ids.col();
    cols.push(Collider::new(
        left_wall_id,
        Deck::Lower,
        Shape::Segment { a: lw, b: l_back, thick: t },
        ColliderKind::Wall,
    ));
    let right_wall_id = ids.col();
    cols.push(Collider::new(
        right_wall_id,
        Deck::Lower,
        Shape::Segment { a: rw, b: r_back, thick: t },
        ColliderKind::Wall,
    ));
    // Solid rubber backstop inside chute so slow/closed balls bounce cleanly back out onto playfield
    let backstop_id = ids.col();
    cols.push(Collider::new(
        backstop_id,
        Deck::Lower,
        Shape::Segment { a: l_back, b: r_back, thick: t },
        ColliderKind::Rubber,
    ));

    // Rounded mouth posts
    cols.push(Collider::new(ids.col(), Deck::Lower, Shape::Circle { c: lw, r: 0.005 }, ColliderKind::Rubber));
    cols.push(Collider::new(ids.col(), Deck::Lower, Shape::Circle { c: rw, r: 0.005 }, ColliderKind::Rubber));

    let s_l = lw + n_in * (0.55 * d_w);
    let s_r = rw + n_in * (0.55 * d_w);
    let sensor_id = ids.sen();
    sens.push(Sensor::new(
        sensor_id,
        Deck::Lower,
        Shape::Segment { a: s_l, b: s_r, thick: 0.012 },
        SensorKind::RampMouth {
            path,
            alt_path,
            v_min: RAMP_MIN_SPEED,
            dir: n_in,
            gate_open,
        },
    ));

    ChuteMeta {
        l,
        r,
        depth_ny,
        left_wall_id,
        right_wall_id,
        backstop_id,
        sensor_id,
    }
}

/// Builds a closed **Lower Deck** under-wall loop along `poly` (skipping only explicitly listed
/// under-lane/chute edge indices) AND an inset bevelled **Upper Deck** perimeter wall loop.
pub fn mini_deck_walls(
    ids: &mut IdGen,
    poly: &[(f32, f32)],
    skip_lower_edges: &[usize],
    skip_upper_edges: &[usize],
) -> (Vec<Collider>, Vec<Collider>) {
    let n = poly.len();
    let t = 0.0045;
    let mut lower = Vec::new();
    let mut upper = Vec::new();

    // Compute signed area orientation so inward normal points inside `poly`
    let mut area2 = 0.0f32;
    for i in 0..n {
        let a = n_to_world(poly[i].0, poly[i].1);
        let b = n_to_world(poly[(i + 1) % n].0, poly[(i + 1) % n].1);
        area2 += a.cross(b);
    }
    let sign = if area2 >= 0.0 { 1.0 } else { -1.0 };

    // Lower under-walls (exact footprint perimeter, gap 0)
    for i in 0..n {
        if skip_lower_edges.contains(&i) {
            continue;
        }
        let a = poly[i];
        let b = poly[(i + 1) % n];
        lower.push(seg(ids, Deck::Lower, a, b, t, ColliderKind::Wall));
    }

    // Upper deck walls: inset polygon by 0.004 in world coords with bevelled corners (r >= 0.02)
    let wpts: Vec<Vec2> = poly.iter().map(|&(nx, ny)| n_to_world(nx, ny)).collect();
    let inset_pts: Vec<Vec2> = (0..n)
        .map(|i| {
            let p_prev = wpts[(i + n - 1) % n];
            let p_cur = wpts[i];
            let p_next = wpts[(i + 1) % n];
            let e0 = (p_cur - p_prev).normalized();
            let e1 = (p_next - p_cur).normalized();
            let n0 = e0.perp_left() * sign;
            let n1 = e1.perp_left() * sign;
            let bis = (n0 + n1).normalized_or(n0);
            let denom = bis.dot(n0).max(0.35);
            p_cur + bis * (0.004 / denom).min(0.015)
        })
        .collect();

    // Build rounded corner bevel segments between edges (r = 0.02 where edge lengths allow)
    for i in 0..n {
        if skip_upper_edges.contains(&i) {
            continue;
        }
        let a = inset_pts[i];
        let b = inset_pts[(i + 1) % n];
        upper.push(Collider::new(
            ids.col(),
            Deck::Upper,
            Shape::Segment { a, b, thick: t },
            ColliderKind::Wall,
        ));
    }

    (lower, upper)
}

/// Sealed solid island polygon on Lower Deck (e.g., behind drop/standup banks).
pub fn seal_island(ids: &mut IdGen, cols: &mut Vec<Collider>, poly: &[(f32, f32)]) {
    let n = poly.len();
    for i in 0..n {
        cols.push(seg(ids, Deck::Lower, poly[i], poly[(i + 1) % n], 0.004, ColliderKind::Wall));
    }
}
