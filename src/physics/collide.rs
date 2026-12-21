use crate::physics::{
    Ball, Collider, ColliderKind, Flipper, Shape, Vec2, BALL_R, CONTACT_EPS, CRADLE_DAMP,
    FLIPPER_FRICTION, FLIPPER_LIVE_CATCH_RESTITUTION, FLIPPER_RESTITUTION, RUBBER_RESTITUTION,
    SLING_MIN_VN, WALL_FRICTION, WALL_RESTITUTION, BUMPER_KICK_SPEED, BUMPER_MIN_VN,
};

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub point: Vec2,
    pub normal: Vec2,
    pub depth: f32,
}

#[inline]
fn closest_on_segment_t(p: Vec2, a: Vec2, b: Vec2) -> (Vec2, f32) {
    let ab = b - a;
    let lsq = ab.len_sq();
    let t = if lsq > 1e-10 {
        ((p - a).dot(ab) / lsq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a + ab * t, t)
}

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

#[inline]
fn clamp_angle_to_arc_flag(theta: f32, a0: f32, a1: f32) -> (f32, bool) {
    let span = a1 - a0;
    if span >= core::f32::consts::TAU - 1e-4 {
        return (theta, false);
    }
    let rel = wrap_pi(theta - a0);
    let tau = core::f32::consts::TAU;
    let rel_pos = if rel < 0.0 { rel + tau } else { rel };
    if rel_pos <= span {
        (a0 + rel_pos, false)
    } else {
        let d0 = tau - rel_pos;
        let d1 = rel_pos - span;
        if d0 < d1 {
            (a0, true)
        } else {
            (a1, true)
        }
    }
}

pub fn closest_point(p: Vec2, shape: Shape) -> (Vec2, f32) {
    match shape {
        Shape::Segment { a, b, thick } => (closest_on_segment_t(p, a, b).0, thick),
        Shape::Circle { c, r } => (c, r),
        Shape::Arc { c, r, a0, a1, thick } => {
            let d = p - c;
            let ang = if d.len_sq() > 1e-10 {
                d.y.atan2(d.x)
            } else {
                0.5 * (a0 + a1)
            };
            let (clamped, _) = clamp_angle_to_arc_flag(ang, a0, a1);
            (c + Vec2::from_angle(clamped) * r, thick)
        }
    }
}

/// Strict proper intersection test between open segments (p0 -> p1) and (a -> b).
#[inline]
pub fn segments_properly_cross(p0: Vec2, p1: Vec2, a: Vec2, b: Vec2) -> bool {
    const EPS: f32 = 1e-8;
    let d1 = p1 - p0;
    let d2 = b - a;
    let o1 = d1.cross(a - p0);
    let o2 = d1.cross(b - p0);
    let o3 = d2.cross(p0 - a);
    let o4 = d2.cross(p1 - a);
    ((o1 > EPS && o2 < -EPS) || (o1 < -EPS && o2 > EPS))
        && ((o3 > EPS && o4 < -EPS) || (o3 < -EPS && o4 > EPS))
}

/// Corner-safe narrowphase: interior contacts orient from `prev_pos` (never flipping at corners),
/// endpoint contacts use radial normal from the endpoint. Fallback for degenerate cases is `-vel.normalized()`.
pub fn narrowphase(shape: Shape, pos: Vec2, prev_pos: Vec2, vel: Vec2) -> Option<Contact> {
    match shape {
        Shape::Segment { a, b, thick } => {
            let (cp, t) = closest_on_segment_t(pos, a, b);
            let ab = b - a;
            let min_dist = BALL_R + thick;
            let is_endpoint = ab.len_sq() <= 1e-10 || t <= 1e-5 || t >= 1.0 - 1e-5;
            let n = if is_endpoint {
                let d = pos - cp;
                if d.len_sq() > 1e-10 {
                    d.normalized()
                } else {
                    (prev_pos - cp).normalized_or(-vel.normalized_or(Vec2::new(0.0, -1.0)))
                }
            } else {
                let n_face = ab.perp_left().normalized();
                let side = (prev_pos - a).dot(n_face);
                if side.abs() > 1e-6 {
                    n_face * side.signum()
                } else {
                    let vn_fallback = -vel.normalized_or(n_face);
                    if vn_fallback.dot(n_face) < 0.0 { -n_face } else { n_face }
                }
            };
            let signed_dist = (pos - cp).dot(n);
            let depth = min_dist - signed_dist;
            if depth > CONTACT_EPS {
                // Only reject genuine back-side non-crossing approaches at endpoints
                if is_endpoint && (pos - cp).len_sq() >= min_dist * min_dist {
                    return None;
                }
                // Guard against pulling a distant ball across an unrelated line segment
                if !is_endpoint && signed_dist < -(BALL_R + thick + 0.05) {
                    return None;
                }
                Some(Contact { point: cp, normal: n, depth })
            } else {
                None
            }
        }
        Shape::Circle { c, r } => {
            let min_dist = BALL_R + r;
            let d_vec = pos - c;
            let d_sq = d_vec.len_sq();
            if d_sq >= min_dist * min_dist {
                return None;
            }
            let d = d_sq.sqrt();
            let n = if d > 1e-6 {
                d_vec * (1.0 / d)
            } else {
                (prev_pos - c).normalized_or(-vel.normalized_or(Vec2::new(0.0, -1.0)))
            };
            let depth = min_dist - d;
            if depth > CONTACT_EPS {
                Some(Contact { point: c, normal: n, depth })
            } else {
                None
            }
        }
        Shape::Arc { c, r, a0, a1, thick } => {
            let d = pos - c;
            let ang = if d.len_sq() > 1e-10 {
                d.y.atan2(d.x)
            } else {
                0.5 * (a0 + a1)
            };
            let (clamped, is_endpoint) = clamp_angle_to_arc_flag(ang, a0, a1);
            let cp = c + Vec2::from_angle(clamped) * r;
            let min_dist = BALL_R + thick;
            let n = if is_endpoint {
                let delta = pos - cp;
                if delta.len_sq() > 1e-10 {
                    delta.normalized()
                } else {
                    (prev_pos - cp).normalized_or(-vel.normalized_or(Vec2::new(0.0, -1.0)))
                }
            } else {
                let n_face = Vec2::from_angle(clamped);
                let prev_r = (prev_pos - c).len();
                let side = prev_r - r;
                if side.abs() > 1e-6 {
                    n_face * side.signum()
                } else {
                    let vn_fb = -vel.normalized_or(-n_face);
                    if vn_fb.dot(n_face) < 0.0 { -n_face } else { n_face }
                }
            };
            let signed_dist = (pos - cp).dot(n);
            let depth = min_dist - signed_dist;
            if depth > CONTACT_EPS {
                if is_endpoint && (pos - cp).len_sq() >= min_dist * min_dist {
                    return None;
                }
                if !is_endpoint && signed_dist < -(BALL_R + thick + 0.05) {
                    return None;
                }
                Some(Contact { point: cp, normal: n, depth })
            } else {
                None
            }
        }
    }
}

/// Position-projection + optional impulse against a collider.
/// Returns `(projected, Option<impact_speed>, gate_passed)`.
pub fn resolve_ball_collider_pass(
    ball: &mut Ball,
    col: &mut Collider,
    apply_impulse: bool,
) -> (bool, Option<f32>, bool) {
    if !col.enabled {
        return (false, None, false);
    }
    if let Some(allow_dir) = col.one_way {
        if ball.vel.dot(allow_dir) > 0.0 {
            let mut gate_passed = false;
            if matches!(col.kind, ColliderKind::Gate)
                && narrowphase(col.shape, ball.pos, ball.prev_pos, ball.vel).is_some()
            {
                let push_spd = ball.vel.dot(allow_dir);
                let target_ang = (0.55 + push_spd * 0.28).clamp(0.45, 1.32);
                if col.gate_angle < target_ang {
                    col.gate_omega = col.gate_omega.max(8.5 + push_spd * 4.0);
                }
                col.flash_timer = 0.14;
                if col.gate_cooldown <= 0.0 {
                    col.gate_cooldown = 0.28;
                    gate_passed = true;
                }
            }
            return (false, None, gate_passed);
        }
    }
    let Some(contact) = narrowphase(col.shape, ball.pos, ball.prev_pos, ball.vel) else {
        return (false, None, false);
    };

    let n = contact.normal;
    ball.pos += n * contact.depth;

    if !apply_impulse {
        return (true, None, false);
    }

    let rel_v = ball.vel - col.surf_vel;
    let vn = rel_v.dot(n);
    if vn >= 0.0 {
        return (true, None, false);
    }
    let impact_speed = -vn;
    let vt = rel_v - n * vn;

    // Captive ball: 1D elastic collision along lane axis (e = 0.9)
    if let ColliderKind::CaptiveBall { axis, .. } = col.kind {
        let ax = axis.normalized_or(Vec2::new(0.0, -1.0));
        let v_ball_ax = ball.vel.dot(ax);
        let v_cap_ax = col.kin_vel;
        let e = 0.9f32;
        if v_ball_ax > v_cap_ax {
            let v1_new = 0.5 * (1.0 - e) * v_ball_ax + 0.5 * (1.0 + e) * v_cap_ax;
            let v2_new = 0.5 * (1.0 + e) * v_ball_ax + 0.5 * (1.0 - e) * v_cap_ax;
            col.kin_vel = v2_new.clamp(-3.0, 3.3);
            let perp = ball.vel - ax * v_ball_ax;
            ball.vel = perp * 0.96 + ax * v1_new;
            col.flash_timer = 0.12;
            return (true, Some(impact_speed), false);
        }
    }

    // Vari-Target: pushes back proportionally at calmer Standard pace, quantised to 4 detents
    if let ColliderKind::VariTarget { axis, travel } = col.kind {
        let ax = axis.normalized_or(Vec2::new(0.0, -1.0));
        let push_spd = rel_v.dot(ax);
        if push_spd > 0.55 && travel > 1e-4 {
            let delta_push = 0.016 * (push_spd - 0.55);
            col.kin_disp = (col.kin_disp + delta_push).clamp(0.0, travel);
            let d = ((col.kin_disp / travel) * 4.0).round() as u8;
            col.vari_detent = d.clamp(1, 4);
            col.flash_timer = 0.15;
        }
    }

    let (e, mu, extra_kick) = match col.kind {
        ColliderKind::Wall | ColliderKind::Gate | ColliderKind::RotatingDoor { .. } | ColliderKind::VariTarget { .. } => {
            (WALL_RESTITUTION, WALL_FRICTION, 0.0)
        }
        ColliderKind::Rubber | ColliderKind::DropTarget { .. } | ColliderKind::Standup { .. } => {
            (RUBBER_RESTITUTION, WALL_FRICTION, 0.0)
        }
        ColliderKind::Bumper | ColliderKind::Bobbing { .. } => (RUBBER_RESTITUTION, 0.05, 0.0),
        ColliderKind::CaptiveBall { .. } => (0.9, 0.04, 0.0),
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
        col.flash_timer = 0.12; // 120 ms dome flash
    } else if matches!(col.kind, ColliderKind::RotatingDoor { .. }) && impact_speed > 0.20 {
        col.flash_timer = 0.45;
    } else if matches!(col.kind, ColliderKind::Gate) && impact_speed > 0.12 {
        col.flash_timer = 0.09;
    }

    let vt_len = vt.len();
    let new_vt = if vt_len > 1e-6 {
        let delta_vn = (new_vn - vn).abs();
        let max_fric = (mu * delta_vn).min(vt_len);
        vt * ((vt_len - max_fric) / vt_len)
    } else {
        Vec2::ZERO
    };
    ball.vel = col.surf_vel + n * new_vn + new_vt;

    (true, Some(impact_speed), false)
}

/// Legacy single-pass helper kept for unit tests calling narrowphase directly.
pub fn resolve_ball_collider(ball: &mut Ball, col: &mut Collider) -> Option<f32> {
    resolve_ball_collider_pass(ball, col, true).1
}

/// Discrete rotating-capsule flipper narrowphase at `fl.angle` (exact at 16 substeps).
/// Returns `(projected, hit_speed, touching_held_up_top)`.
pub fn resolve_ball_flipper_pass(
    ball: &mut Ball,
    fl: &Flipper,
    dt: f32,
    apply_impulse: bool,
) -> (bool, Option<f32>, bool) {
    let x1 = Vec2::from_angle(fl.angle);
    let y1 = x1.perp_left();
    // Upper surface normal of blade: physics +y points downward, so top face normal is -y1 for left
    // flippers and +y1 for right flippers (since right flipper points left, rest ~ 150 deg).
    let up_n = if y1.y < 0.0 { y1 } else { -y1 };

    let x0 = Vec2::from_angle(fl.prev_angle);
    let y0 = x0.perp_left();

    let prev_rel = ball.prev_pos - fl.pivot;
    let _pre_lx = prev_rel.dot(x0);
    let pre_ly = prev_rel.dot(y0);

    let cur_rel = ball.pos - fl.pivot;
    let cur_lx = cur_rel.dot(x1);
    let cur_ly = cur_rel.dot(y1);

    let t = (cur_lx / fl.len).clamp(0.0, 1.0);
    let r_at = fl.radius_at(t);
    let q = fl.pivot + x1 * (t * fl.len);
    let min_dist = BALL_R + r_at;

    let flipped_side = (pre_ly.abs() > 1e-5)
        && (pre_ly.signum() != cur_ly.signum())
        && cur_lx >= -fl.r_base
        && cur_lx <= fl.len + fl.r_tip;

    let delta = ball.pos - q;
    let d_sq = delta.len_sq();

    if !flipped_side && d_sq >= min_dist * min_dist {
        return (false, None, false);
    }

    let is_interior = t > 1e-4 && t < 1.0 - 1e-4;
    let n = if flipped_side {
        y1 * pre_ly.signum()
    } else if is_interior {
        let side = if pre_ly.abs() > 1e-5 {
            pre_ly.signum()
        } else {
            cur_ly.signum()
        };
        let cand = y1 * if side == 0.0 { -1.0 } else { side };
        if cand.dot(delta) >= -min_dist * 0.99 {
            cand
        } else {
            delta.normalized_or(cand)
        }
    } else {
        let d = d_sq.sqrt();
        if d > 1e-6 {
            delta * (1.0 / d)
        } else {
            y1 * if pre_ly >= 0.0 { 1.0 } else { -1.0 }
        }
    };

    let depth = if flipped_side {
        min_dist + delta.dot(-n).max(0.0)
    } else {
        min_dist - delta.dot(n)
    };
    if depth <= CONTACT_EPS && !flipped_side {
        return (false, None, false);
    }

    ball.pos = q + n * (min_dist + CONTACT_EPS);

    let held_up = fl.target_up && !fl.locked && fl.omega.abs() < 1e-3;
    let on_top_face = n.dot(up_n) > 0.35;
    let touching_cradle = held_up && on_top_face;

    if !apply_impulse {
        return (true, None, touching_cradle);
    }

    let contact = q + n * r_at;
    let v_surf = fl.surface_vel(contact, fl.omega);
    let rel_v = ball.vel - v_surf;
    let vn = rel_v.dot(n);
    let vt = rel_v - n * vn;

    if touching_cradle {
        // Apply extra tangential cradle damping every substep the ball rests on the held blade
        let damp = (1.0 - CRADLE_DAMP * dt).max(0.0);
        let damped_vt = vt * damp;
        if vn < 0.0 {
            // Live catch: lower restitution (0.25) absorbs bounce energy cleanly
            let new_vn = -FLIPPER_LIVE_CATCH_RESTITUTION * vn;
            ball.vel = v_surf + n * new_vn + damped_vt;
            let spd = -vn;
            return (true, if spd > 0.12 { Some(spd) } else { None }, true);
        } else {
            ball.vel = v_surf + n * vn + damped_vt;
            return (true, None, true);
        }
    }

    if vn < 0.0 {
        // Live catch applies when landing on a held-up flipper even if slightly off-top
        let rest = if held_up {
            FLIPPER_LIVE_CATCH_RESTITUTION
        } else {
            FLIPPER_RESTITUTION
        };
        let mut new_vn = -rest * vn;
        let v_surf_n = v_surf.dot(n);
        if v_surf_n > 0.2 {
            new_vn = new_vn.max(0.15);
        }
        let new_vt = vt * (1.0 - FLIPPER_FRICTION);
        ball.vel = v_surf + n * new_vn + new_vt;
        let spd = (-vn).max(v_surf.len());
        (true, Some(spd), false)
    } else {
        (true, None, touching_cradle)
    }
}

pub fn resolve_ball_flipper(ball: &mut Ball, fl: &Flipper, dt: f32) -> Option<f32> {
    resolve_ball_flipper_pass(ball, fl, dt, true).1
}
