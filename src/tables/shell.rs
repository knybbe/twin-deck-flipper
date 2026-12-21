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

    // Outer left wall: starts where continuous top arch joins tangentially at ny = 0.2425 (y = 0.485)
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

    // Plunger lane outer right wall (joins top arch tangentially at ny = 0.2425) & bottom stop
    cols.push(seg(ids, Deck::Lower, (0.97, 0.2425), (0.97, 0.965), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.885, 0.965), (0.97, 0.965), t, wall));

    // Single unbroken commercial pinball semicircular top orbit arch:
    // center (0.495, 0.485), r = 0.475 -> tangent to x=0.02, y=0.01, and x=0.97!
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

    // One-way plunger exit gate straight across mouth at x=0.885 (zero narrowing of right orbit!)
    // At x=0.885, arch y = 0.485 - sqrt(0.475^2 - 0.390^2) = 0.214 (ny = 0.107).
    let mut gate = seg(ids, Deck::Lower, (0.885, 0.2425), (0.885, 0.107), 0.004, ColliderKind::Gate);
    gate.one_way = Some(Vec2::new(-1.0, 0.0));
    cols.push(gate);

    // Lower deck perimeter walls under Upper Deck plate (widened slightly so orbits >= 2.85 * BALL_R)
    cols.push(seg(ids, Deck::Lower, (0.104, 0.185), (0.104, 0.475), t, wall));
    cols.push(seg(ids, Deck::Lower, (0.796, 0.185), (0.796, 0.475), t, wall));

    // Pitched dome back edge of plate perimeter (~21 deg slope, massive clearance below top arch!)
    let slope_a = 0.36f32;
    arc_poly(ids, Deck::Lower, 0.166, 0.370, 0.062, pi, 1.5 * pi - slope_a, 10, t, &mut cols);
    cols.push(Collider::new(
        ids.col(),
        Deck::Lower,
        Shape::Segment {
            a: Vec2::new(0.144, 0.312),
            b: Vec2::new(0.45, 0.200),
            thick: t,
        },
        wall,
    ));
    cols.push(Collider::new(
        ids.col(),
        Deck::Lower,
        Shape::Segment {
            a: Vec2::new(0.45, 0.200),
            b: Vec2::new(0.756, 0.312),
            thick: t,
        },
        wall,
    ));
    arc_poly(ids, Deck::Lower, 0.734, 0.370, 0.062, 1.5 * pi + slope_a, 2.0 * pi, 10, t, &mut cols);

    // Front wall of plate perimeter near ny = 0.475 with gentle chevron bevel & ramp mouth gaps
    let front_ny = |nx: f32| -> f32 {
        0.475 - 0.010 * (1.0 - ((nx - 0.45).abs() / 0.346)).clamp(0.0, 1.0)
    };
    let mut gaps: Vec<(f32, f32)> = ramp_gaps_nx.to_vec();
    gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut cur_x = 0.104;
    for (g0, g1) in gaps {
        if g0 > cur_x + 0.005 {
            if cur_x < 0.45 && g0 > 0.45 {
                cols.push(seg(ids, Deck::Lower, (cur_x, front_ny(cur_x)), (0.45, front_ny(0.45)), t, wall));
                cols.push(seg(ids, Deck::Lower, (0.45, front_ny(0.45)), (g0, front_ny(g0)), t, wall));
            } else {
                cols.push(seg(ids, Deck::Lower, (cur_x, front_ny(cur_x)), (g0, front_ny(g0)), t, wall));
            }
        }
        cur_x = cur_x.max(g1);
    }
    if cur_x < 0.796 - 0.005 {
        if cur_x < 0.45 {
            cols.push(seg(ids, Deck::Lower, (cur_x, front_ny(cur_x)), (0.45, front_ny(0.45)), t, wall));
            cols.push(seg(ids, Deck::Lower, (0.45, front_ny(0.45)), (0.796, front_ny(0.796)), t, wall));
        } else {
            cols.push(seg(ids, Deck::Lower, (cur_x, front_ny(cur_x)), (0.796, front_ny(0.796)), t, wall));
        }
    }

    // Inlane / outlane dividers & inlane feed rails to flipper bases (all channels >= 2.65 * BALL_R)
    for sign_mir in [false, true] {
        let mx = |x: f32| if sign_mir { mirror_nx(x) } else { x };
        // Divider rail at 0.118 (outlane 0.075, inlane 0.069)
        cols.push(seg(ids, Deck::Lower, (mx(0.118), 0.72), (mx(0.118), 0.86), t, wall));
        // Rounded rubber post at top of divider
        cols.push(Collider::new(
            ids.col(),
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(mx(0.118), 0.72),
                r: 0.008,
            },
            rub,
        ));
        // Inlane feed guide flush with top of lower flipper pivot shoulder (seamless 32 deg roll onto blade!)
        cols.push(seg(ids, Deck::Lower, (mx(0.118), 0.840), (mx(0.298), 0.8965), t, wall));

        // Slingshot triangle lifted cleanly above inlane: (0.20, 0.72), (0.20, 0.805), (0.27, 0.840)
        let a = (mx(0.20), 0.72);
        let b = (mx(0.20), 0.805);
        let c = (mx(0.27), 0.840);
        cols.push(seg(ids, Deck::Lower, a, b, t, rub));
        cols.push(seg(ids, Deck::Lower, b, c, t, rub));
        let face_a = n_to_world(mx(0.205), 0.72);
        let face_b = n_to_world(mx(0.27), 0.838);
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
                    r: 0.008,
                },
                rub,
            ));
        }

        // Small rubber return guide posts at orbit mouths
        cols.push(Collider::new(
            ids.col(),
            Deck::Lower,
            Shape::Circle {
                c: n_to_world(mx(0.104), 0.475),
                r: 0.009,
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
            a: n_to_world(0.89, 0.22),
            b: n_to_world(0.965, 0.22),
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

    // Plate perimeter walls: nx 0.098..0.802, rounded top corners r=0.062 (NO dead pockets below inlanes!)
    let (l_side_bot, r_side_bot) = if custom_flippers.is_some() {
        (0.285, 0.335)
    } else {
        (0.312, 0.312)
    };
    cols.push(seg(ids, Deck::Upper, (0.098, 0.076), (0.098, l_side_bot), t, ColliderKind::Wall));
    cols.push(seg(ids, Deck::Upper, (0.802, 0.076), (0.802, r_side_bot), t, ColliderKind::Wall));
    arc_poly(ids, Deck::Upper, 0.16, 0.152, 0.062, pi, 1.5 * pi, 12, t, &mut cols);
    cols.push(Collider::new(
        ids.col(),
        Deck::Upper,
        Shape::Segment {
            a: Vec2::new(0.16, 0.09),
            b: Vec2::new(0.45, 0.086),
            thick: t,
        },
        ColliderKind::Wall,
    ));
    cols.push(Collider::new(
        ids.col(),
        Deck::Upper,
        Shape::Segment {
            a: Vec2::new(0.45, 0.086),
            b: Vec2::new(0.74, 0.09),
            thick: t,
        },
        ColliderKind::Wall,
    ));
    arc_poly(ids, Deck::Upper, 0.74, 0.152, 0.062, 1.5 * pi, 2.0 * pi, 12, t, &mut cols);

    let (d0, d1) = custom_drain_nx.unwrap_or((0.39, 0.51));
    let drain_ny = if custom_flippers.is_some() { 0.472 } else { 0.470 };

    if let Some((lf, rf)) = custom_flippers {
        // Canyon Vault asymmetric upper deck inlanes flush to flipper pivots + sealed drain funnels
        cols.push(seg(ids, Deck::Upper, (0.098, 0.285), (0.12, 0.31), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.12, 0.31), (lf.0 - 0.007, lf.1 - 0.0065), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.802, 0.335), (0.78, 0.36), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.78, 0.36), (rf.0 + 0.007, rf.1 - 0.0065), t, ColliderKind::Wall));
        // Seal underside of pivots straight into upper drain (zero behind-flipper pocket!)
        cols.push(seg(ids, Deck::Upper, (lf.0 - 0.007, lf.1 + 0.010), (d0, drain_ny), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (rf.0 + 0.007, rf.1 + 0.010), (d1, drain_ny), t, ColliderKind::Wall));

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
        // Symmetric upper inlanes flush to flipper pivots + sealed steep drain funnels
        cols.push(seg(ids, Deck::Upper, (0.098, 0.312), (0.13, 0.34), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.13, 0.34), (0.328, 0.4185), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.802, 0.312), (0.77, 0.34), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.77, 0.34), (0.572, 0.4185), t, ColliderKind::Wall));
        // Seal underside of pivots straight into upper drain (zero behind-flipper pocket!)
        cols.push(seg(ids, Deck::Upper, (0.328, 0.435), (d0, drain_ny), t, ColliderKind::Wall));
        cols.push(seg(ids, Deck::Upper, (0.572, 0.435), (d1, drain_ny), t, ColliderKind::Wall));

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
