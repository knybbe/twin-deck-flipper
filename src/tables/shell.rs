use crate::physics::{
    mirror_nx, n_to_world, Collider, ColliderKind, Deck, Flipper, PathId, Sensor, SensorKind,
    Shape, Side, Vec2,
};
use crate::tables::DeckDef;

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
            thick: thick.max(0.004),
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
                thick: thick.max(0.004),
            },
            ColliderKind::Wall,
        ));
        prev = cur;
    }
}

pub struct ShellHandles {
    pub drain_sensor: u32,
    pub upper_drain_sensor: u32,
    pub plunger_gate_sensor: u32,
    pub left_orbit_sensor: u32,
    pub right_orbit_sensor: u32,
}

/// Builds the shared Lower Deck geometry with optional gaps in the plate front wall (`ny = 0.475`)
/// so ramp mouths open cleanly into Upper Deck ramps.
pub fn build_lower_shell(
    ids: &mut IdGen,
    ramp_gaps_nx: &[(f32, f32)],
    sling_kick: f32,
) -> (DeckDef, u32, u32, u32, u32) {
    let mut cols = Vec::new();
    let mut sens = Vec::new();
    let mut fls = Vec::new();
    let wall = ColliderKind::Wall;
    let rub = ColliderKind::Rubber;
    let t = 0.005;
    let pi = core::f32::consts::PI;

    // Outer left wall: (0.02, 0.09) -> (0.02, 0.62) -> (0.04, 0.70) -> (0.04, 0.88) -> (0.27, 0.975)
    cols.push(seg(ids, Deck::Lower, (0.02, 0.09), (0.02, 0.62), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.02, 0.62), (0.04, 0.70), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.04, 0.70), (0.04, 0.88), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.04, 0.88), (0.27, 0.975), t, wall));

    // Bottom drain opening apron guide (hidden under 3D apron)
    cols.push(seg(ids, Deck::Lower, (0.27, 0.975), (0.27, 1.00), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.63, 0.975), (0.63, 1.00), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.27, 1.00), (0.63, 1.00), t, wall));

    // Outer right playfield wall (up to plunger inner wall)
    cols.push(seg(ids, Deck::Lower, (0.885, 0.115), (0.885, 0.62), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.885, 0.62), (0.86, 0.70), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.86, 0.70), (0.86, 0.88), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.86, 0.88), (0.63, 0.975), t, wall));

    // Plunger lane outer right wall & bottom stop
    cols.push(seg(ids, Deck::Lower, (0.97, 0.09), (0.97, 0.965), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.885, 0.965), (0.97, 0.965), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.885, 0.62), (0.885, 0.965), t, wall));

    // Top outer circular arcs (in physics Y = 2*ny!) and top straight wall
    // Left arc center (0.19, 0.18w), r = 0.17 -> touches x=0.02 and y=0.01 (ny=0.005)
    arc_poly(ids, Deck::Lower, 0.19, 0.18, 0.17, pi, 1.5 * pi, 14, t, &mut cols);
    // Top straight run
    cols.push(Collider::new(
        ids.col(),
        Deck::Lower,
        Shape::Segment {
            a: Vec2::new(0.19, 0.01),
            b: Vec2::new(0.80, 0.01),
            thick: t,
        },
        wall,
    ));
    // Right arc center (0.80, 0.18w), r = 0.17 -> touches y=0.01 and x=0.97
    arc_poly(ids, Deck::Lower, 0.80, 0.18, 0.17, 1.5 * pi, 2.0 * pi, 14, t, &mut cols);

    // One-way plunger exit gate: lets balls moving up-left leave plunger lane, stops playfield balls going back right
    let mut gate = seg(ids, Deck::Lower, (0.885, 0.115), (0.84, 0.012), 0.004, ColliderKind::Gate);
    gate.one_way = Some(Vec2::new(-0.92, -0.35));
    cols.push(gate);

    // Lower deck perimeter walls under Upper Deck plate (prevents balls from going under plate)
    // Left side wall of plate (0.098, 0.085..0.475)
    cols.push(seg(ids, Deck::Lower, (0.098, 0.085), (0.098, 0.475), t, wall));
    // Right side wall of plate (0.802, 0.085..0.475)
    cols.push(seg(ids, Deck::Lower, (0.802, 0.085), (0.802, 0.475), t, wall));
    // Top rounded corners and back edge of plate perimeter
    arc_poly(ids, Deck::Lower, 0.16, 0.17, 0.062, pi, 1.5 * pi, 8, t, &mut cols);
    cols.push(Collider::new(
        ids.col(),
        Deck::Lower,
        Shape::Segment {
            a: Vec2::new(0.16, 0.108),
            b: Vec2::new(0.74, 0.108),
            thick: t,
        },
        wall,
    ));
    arc_poly(ids, Deck::Lower, 0.74, 0.17, 0.062, 1.5 * pi, 2.0 * pi, 8, t, &mut cols);

    // Front wall of plate perimeter at ny = 0.475 with ramp mouth gaps cut out
    let mut gaps: Vec<(f32, f32)> = ramp_gaps_nx.to_vec();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cur_x = 0.098;
    for (g0, g1) in gaps {
        if g0 > cur_x + 0.005 {
            cols.push(seg(ids, Deck::Lower, (cur_x, 0.475), (g0, 0.475), t, wall));
        }
        cur_x = cur_x.max(g1);
    }
    if cur_x < 0.802 - 0.005 {
        cols.push(seg(ids, Deck::Lower, (cur_x, 0.475), (0.802, 0.475), t, wall));
    }

    // Inlane / outlane dividers & inlane feed rails to flipper bases
    for sign_mir in [false, true] {
        let mx = |x: f32| if sign_mir { mirror_nx(x) } else { x };
        // Divider rail
        cols.push(seg(ids, Deck::Lower, (mx(0.11), 0.72), (mx(0.11), 0.86), t, wall));
        // Rounded rubber post at top of divider
        cols.push(Collider::new(
            ids.col(),
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(mx(0.11), 0.72),
                r: 0.009,
            },
            rub,
        ));
        // Inlane feed guide into lower flipper base
        cols.push(seg(ids, Deck::Lower, (mx(0.11), 0.86), (mx(0.282), 0.898), t, wall));

        // Slingshot triangle: (0.20, 0.74), (0.20, 0.83), (0.27, 0.868)
        let a = (mx(0.20), 0.74);
        let b = (mx(0.20), 0.83);
        let c = (mx(0.27), 0.868);
        cols.push(seg(ids, Deck::Lower, a, b, t, rub));
        cols.push(seg(ids, Deck::Lower, b, c, t, rub));
        let face_a = n_to_world(mx(0.205), 0.74);
        let face_b = n_to_world(mx(0.27), 0.865);
        let edge = (face_b - face_a).normalized();
        // Normal pointing inward/upward toward playfield center
        let n_cand = edge.perp_left();
        let center_dir = (n_to_world(0.45, 0.70) - face_a.lerp(face_b, 0.5)).normalized();
        let active_n = if n_cand.dot(center_dir) > 0.0 { n_cand } else { -n_cand };
        cols.push(Collider::new(
            ids.col(),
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
        // Rubber corner posts on slingshots
        for p in [a, b, c] {
            cols.push(Collider::new(
                ids.col(),
                Deck::Lower,
                Shape::Circle {
                    c: n_to_world(p.0, p.1),
                    r: 0.009,
                },
                rub,
            ));
        }

        // Small rubber return guide posts at orbit mouths
        cols.push(Collider::new(
            ids.col(),
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(mx(0.098), 0.475),
                r: 0.010,
            },
            rub,
        ));
    }

    // Lower flippers: pivots L (0.305, 0.905), R (0.595, 0.905), len 0.115, r_base 0.022, r_tip 0.012
    let deg = core::f32::consts::PI / 180.0;
    fls.push(Flipper::new(
        ids.fl(),
        Deck::Lower,
        Side::Left,
        n_to_world(0.305, 0.905),
        0.115,
        0.022,
        0.012,
        30.0 * deg,
        -25.0 * deg,
    ));
    fls.push(Flipper::new(
        ids.fl(),
        Deck::Lower,
        Side::Right,
        n_to_world(0.595, 0.905),
        0.115,
        0.022,
        0.012,
        (180.0 - 30.0) * deg,
        (180.0 + 25.0) * deg,
    ));

    // Shared lower sensors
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
            a: n_to_world(0.89, 0.12),
            b: n_to_world(0.965, 0.12),
            thick: 0.015,
        },
        SensorKind::PlungerGate,
    ));

    let l_orb = ids.sen();
    sens.push(Sensor::new(
        l_orb,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.025, 0.25),
            b: n_to_world(0.095, 0.25),
            thick: 0.014,
        },
        SensorKind::Orbit {
            dir: Vec2::new(0.0, -1.0),
            side_tag: 1,
        },
    ));

    let r_orb = ids.sen();
    sens.push(Sensor::new(
        r_orb,
        Deck::Lower,
        Shape::Segment {
            a: n_to_world(0.805, 0.25),
            b: n_to_world(0.88, 0.25),
            thick: 0.014,
        },
        SensorKind::Orbit {
            dir: Vec2::new(0.0, -1.0),
            side_tag: 2,
        },
    ));

    (
        DeckDef {
            deck: Deck::Lower,
            colliders: cols,
            flippers: fls,
            sensors: sens,
            holes: Vec::new(),
        },
        drain_id,
        pgate_id,
        l_orb,
        r_orb,
    )
}

/// Builds the shared Upper Deck plate walls, inlanes, flippers, and upper drain sensor.
pub type FlipperSpec = (f32, f32, f32, f32, f32);

pub fn build_upper_shell(
    ids: &mut IdGen,
    return_path: PathId,
    custom_flippers: Option<(FlipperSpec, FlipperSpec)>,
    custom_drain_nx: Option<(f32, f32)>,
) -> (DeckDef, u32) {
    let mut cols = Vec::new();
    let mut fls = Vec::new();
    let mut sens = Vec::new();
    let t = 0.005;
    let pi = core::f32::consts::PI;
    let deg = pi / 180.0;

    // Plate perimeter walls: nx 0.098..0.802, ny 0.045..0.47, rounded top corners r=0.06
    cols.push(seg(ids, Deck::Upper, (0.098, 0.085), (0.098, 0.47), t, ColliderKind::Wall));
    cols.push(seg(ids, Deck::Upper, (0.802, 0.085), (0.802, 0.47), t, ColliderKind::Wall));
    arc_poly(ids, Deck::Upper, 0.16, 0.152, 0.062, pi, 1.5 * pi, 10, t, &mut cols);
    cols.push(Collider::new(
        ids.col(),
        Deck::Upper,
        Shape::Segment {
            a: Vec2::new(0.16, 0.09),
            b: Vec2::new(0.74, 0.09),
            thick: t,
        },
        ColliderKind::Wall,
    ));
    arc_poly(ids, Deck::Upper, 0.74, 0.152, 0.062, 1.5 * pi, 2.0 * pi, 10, t, &mut cols);

    let (d0, d1) = custom_drain_nx.unwrap_or((0.39, 0.51));
    // Dead-space front apron guides stopping balls from sitting on plate corners
    cols.push(seg(ids, Deck::Upper, (0.098, 0.47), (d0, 0.47), t, ColliderKind::Wall));
    cols.push(seg(ids, Deck::Upper, (d1, 0.47), (0.802, 0.47), t, ColliderKind::Wall));

    if let Some((lf, rf)) = custom_flippers {
        // Canyon Vault asymmetric upper deck inlanes + flippers
        cols.push(seg(ids, Deck::Upper, (0.12, 0.31), (0.255, 0.385), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.78, 0.36), (0.612, 0.425), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.098, 0.31), (0.12, 0.31), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.78, 0.36), (0.802, 0.36), t, ColliderKind::Wall));

        fls.push(Flipper::new(
            ids.fl(),
            Deck::Upper,
            Side::Left,
            n_to_world(lf.0, lf.1),
            lf.2,
            0.018,
            0.010,
            lf.3 * deg,
            lf.4 * deg,
        ));
        fls.push(Flipper::new(
            ids.fl(),
            Deck::Upper,
            Side::Right,
            n_to_world(rf.0, rf.1),
            rf.2,
            0.018,
            0.010,
            (180.0 - rf.3) * deg,
            (180.0 - rf.4) * deg,
        ));
    } else {
        // Default symmetric upper inlanes & flippers
        cols.push(seg(ids, Deck::Upper, (0.13, 0.34), (0.315, 0.415), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.77, 0.34), (0.585, 0.415), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.098, 0.34), (0.13, 0.34), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.77, 0.34), (0.802, 0.34), t, ColliderKind::Wall));

        fls.push(Flipper::new(
            ids.fl(),
            Deck::Upper,
            Side::Left,
            n_to_world(0.335, 0.425),
            0.085,
            0.018,
            0.010,
            28.0 * deg,
            -25.0 * deg,
        ));
        fls.push(Flipper::new(
            ids.fl(),
            Deck::Upper,
            Side::Right,
            n_to_world(0.565, 0.425),
            0.085,
            0.018,
            0.010,
            (180.0 - 28.0) * deg,
            (180.0 + 25.0) * deg,
        ));
    }

    let udrain = ids.sen();
    sens.push(Sensor::new(
        udrain,
        Deck::Upper,
        Shape::Segment {
            a: n_to_world(d0, 0.462),
            b: n_to_world(d1, 0.462),
            thick: 0.018,
        },
        SensorKind::UpperDrain { return_path },
    ));

    (
        DeckDef {
            deck: Deck::Upper,
            colliders: cols,
            flippers: fls,
            sensors: sens,
            holes: Vec::new(),
        },
        udrain,
    )
}
