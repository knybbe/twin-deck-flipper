use crate::physics::{Ball, Collider, ColliderKind, Flipper, Shape, Vec2, BALL_R, CONTACT_EPS};
use crate::physics::{BUMPER_KICK_SPEED, BUMPER_MIN_VN, FLIPPER_FRICTION, FLIPPER_RESTITUTION};
use crate::physics::{RUBBER_RESTITUTION, SLING_MIN_VN, WALL_FRICTION, WALL_RESTITUTION};

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub point: Vec2,
    pub normal: Vec2,
    pub dist: f32,
    pub radius: f32,
}

#[inline]
fn closest_on_segment(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let ab = b - a;
    let lsq = ab.len_sq();
    let t = if lsq > 1e-10 {
        ((p - a).dot(ab) / lsq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    a + ab * t
}

/// Normalize angle delta into [-PI, PI].
#[inline]
fn wrap_pi(mut a: f32) -> f32 {
    let pi = core::f32::consts::PI;
    let tau = core::f32::consts::TAU;
    while a > pi {
        a -= tau;
    }
    while a < -pi {
        a += tau;
    }
    a
}

/// Test whether angle theta lies inside the arc span [a0, a1] (counter-clockwise positive in physics frame, a1 > a0).
#[inline]
fn clamp_angle_to_arc(theta: f32, a0: f32, a1: f32) -> f32 {
    let span = a1 - a0;
    if span >= core::f32::consts::TAU - 1e-4 {
        return theta;
    }
    let rel = wrap_pi(theta - a0);
    // Normalize relative angle to [0, TAU)
    let tau = core::f32::consts::TAU;
    let rel_pos = if rel < 0.0 { rel + tau } else { rel };
    if rel_pos <= span {
        a0 + rel_pos
    } else {
        let d0 = tau - rel_pos;
        let d1 = rel_pos - span;
        if d0 < d1 {
            a0
        } else {
            a1
        }
    }
}

pub fn closest_point(p: Vec2, shape: Shape) -> (Vec2, f32) {
    match shape {
        Shape::Segment { a, b, thick } => (closest_on_segment(p, a, b), thick),
        Shape::Circle { c, r } => (c, r),
        Shape::Arc { c, r, a0, a1, thick } => {
            let d = p - c;
            let ang = if d.len_sq() > 1e-10 {
                d.y.atan2(d.x)
            } else {
                0.5 * (a0 + a1)
            };
            let clamped = clamp_angle_to_arc(ang, a0, a1);
            (c + Vec2::from_angle(clamped) * r, thick)
        }
    }
}

/// Resolve a ball against a single collider with side memory and one-way filtering.
/// Returns Some(impact_speed) if a bounce/hit occurred.
pub fn resolve_ball_collider(ball: &mut Ball, col: &Collider) -> Option<f32> {
    if !col.enabled {
        return None;
    }
    if let Some(allow_dir) = col.one_way {
        if ball.vel.dot(allow_dir) > 0.0 {
            return None;
        }
    }
    let (q, thick) = closest_point(ball.pos, col.shape);
    let min_dist = BALL_R + thick;
    let delta = ball.pos - q;
    let d_sq = delta.len_sq();
    if d_sq >= min_dist * min_dist {
        return None;
    }

    // Side memory: orient normal toward prev_pos side of the closest point
    let (prev_q, _) = closest_point(ball.prev_pos, col.shape);
    let prev_side = ball.prev_pos - prev_q;
    let d = d_sq.sqrt();
    let mut n = if d > 1e-6 {
        delta * (1.0 / d)
    } else {
        prev_side.normalized_or(Vec2::new(0.0, -1.0))
    };
    if prev_side.len_sq() > 1e-9 && n.dot(prev_side) < 0.0 {
        n = -n;
        // Reflect ball cleanly back across shape center
        ball.pos = q + n * (min_dist + CONTACT_EPS);
    } else {
        ball.pos = q + n * (min_dist + CONTACT_EPS);
    }

    let rel_v = ball.vel - col.surf_vel;
    let vn = rel_v.dot(n);
    if vn >= 0.0 {
        return None;
    }
    let impact_speed = -vn;
    let vt = rel_v - n * vn;

    let (e, mu, extra_kick) = match col.kind {
        ColliderKind::Wall | ColliderKind::Gate | ColliderKind::RotatingDoor { .. } => {
            (WALL_RESTITUTION, WALL_FRICTION, 0.0)
        }
        ColliderKind::Rubber | ColliderKind::DropTarget { .. } | ColliderKind::Standup { .. } => {
            (RUBBER_RESTITUTION, WALL_FRICTION, 0.0)
        }
        ColliderKind::Bumper | ColliderKind::Bobbing { .. } => (RUBBER_RESTITUTION, 0.05, 0.0),
        ColliderKind::Sling { kick, active_normal } => {
            let active = n.dot(active_normal) > 0.55 && impact_speed > SLING_MIN_VN;
            (RUBBER_RESTITUTION, WALL_FRICTION, if active { kick } else { 0.0 })
        }
        ColliderKind::MovingShield { .. } => (0.6, 0.1, 0.0),
    };

    let mut new_vn = -e * vn + extra_kick;
    if matches!(col.kind, ColliderKind::Bumper | ColliderKind::Bobbing { .. })
        && impact_speed > BUMPER_MIN_VN
    {
        new_vn = new_vn.max(BUMPER_KICK_SPEED);
    }

    // Coulomb tangential friction proportional to normal impulse (prevents sandpaper drag on smooth curved rails!)
    let vt_len = vt.len();
    let new_vt = if vt_len > 1e-6 {
        let delta_vn = (new_vn - vn).abs();
        let max_fric = (mu * delta_vn).min(vt_len);
        vt * ((vt_len - max_fric) / vt_len)
    } else {
        Vec2::ZERO
    };
    ball.vel = col.surf_vel + n * new_vn + new_vt;

    Some(impact_speed)
}

/// Swept rotating capsule collision for flippers with micro-stepping (up to 4 steps).
pub fn resolve_ball_flipper(ball: &mut Ball, fl: &Flipper, dt: f32) -> Option<f32> {
    let d_theta = fl.angle - fl.prev_angle;
    let sweep = d_theta.abs() * fl.len + ball.vel.len() * dt;
    let steps = ((sweep / (0.5 * BALL_R)).ceil() as usize).clamp(1, 4);
    let sub_dt = dt / steps as f32;
    let mut best_hit: Option<f32> = None;

    for i in 0..steps {
        let a0 = fl.prev_angle + d_theta * (i as f32 / steps as f32);
        let a1 = fl.prev_angle + d_theta * ((i + 1) as f32 / steps as f32);
        let omega = if sub_dt > 1e-7 { (a1 - a0) / sub_dt } else { fl.omega };

        let x0 = Vec2::from_angle(a0);
        let y0 = x0.perp_left();
        let x1 = Vec2::from_angle(a1);
        let y1 = x1.perp_left();

        // Ball local coordinates at previous angle (pre-step) and new angle (post-step)
        let prev_rel = ball.prev_pos - fl.pivot;
        let pre_lx = prev_rel.dot(x0);
        let pre_ly = prev_rel.dot(y0);

        let cur_rel = ball.pos - fl.pivot;
        let cur_lx = cur_rel.dot(x1);
        let cur_ly = cur_rel.dot(y1);

        let t = (cur_lx / fl.len).clamp(0.0, 1.0);
        let r_at = fl.radius_at(t);
        let q = fl.pivot + x1 * (t * fl.len);
        let min_dist = BALL_R + r_at;

        // Detect crossing of the centerline during fast swing
        let flipped_side = (pre_ly.abs() > 1e-5)
            && (pre_ly.signum() != cur_ly.signum())
            && cur_lx >= -fl.r_base
            && cur_lx <= fl.len + fl.r_tip;

        let delta = ball.pos - q;
        let d_sq = delta.len_sq();

        if flipped_side || d_sq < min_dist * min_dist {
            let n = if flipped_side {
                y1 * pre_ly.signum()
            } else {
                let d = d_sq.sqrt();
                if d > 1e-6 {
                    let candidate = delta * (1.0 / d);
                    if pre_lx >= -fl.r_base
                        && pre_lx <= fl.len + fl.r_tip
                        && pre_ly.abs() > 0.002
                        && candidate.dot(y1) * pre_ly < 0.0
                    {
                        -candidate
                    } else {
                        candidate
                    }
                } else {
                    y1 * if pre_ly >= 0.0 { 1.0 } else { -1.0 }
                }
            };

            let contact = q + n * r_at;
            ball.pos = q + n * (min_dist + CONTACT_EPS);

            let v_surf = fl.surface_vel(contact, omega);
            let rel_v = ball.vel - v_surf;
            let vn = rel_v.dot(n);
            if vn < 0.0 {
                let vt = rel_v - n * vn;
                let mut new_vn = -FLIPPER_RESTITUTION * vn;
                // Add slight crisp lift when actively swinging upward into the ball
                let v_surf_n = v_surf.dot(n);
                if v_surf_n > 0.2 {
                    new_vn = new_vn.max(0.15);
                }
                let new_vt = vt * (1.0 - FLIPPER_FRICTION);
                ball.vel = v_surf + n * new_vn + new_vt;
                let spd = (-vn).max(v_surf.len());
                best_hit = Some(best_hit.map_or(spd, |prev| prev.max(spd)));
            }
        }
    }
    best_hit
}
