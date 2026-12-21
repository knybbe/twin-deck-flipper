use crate::physics::collide::{
    resolve_ball_collider_pass, resolve_ball_flipper_pass, segments_properly_cross,
};
use crate::physics::grid::Grid;
use crate::physics::{
    n_to_world, Ball, BallId, BallMode, Collider, ColliderId, ColliderKind, Deck, Flipper, Hole,
    PathId, PhysCmd, PhysEvent, Sensor, SensorKind, Shape, Side, SpawnPoint, TransitPath, Vec2,
    BALL_BALL_RESTITUTION, BALL_R, COLLISION_PASSES, CONTAIN_INSET, CRADLE_SPEED, DT,
    GRAVITY_LOWER, GRAVITY_UPPER, NUDGE_DV_X, NUDGE_DV_Y, NUDGE_UP_DV_Y, PLUNGER_V_MIN,
    PLUNGER_V_RANGE, RAMP_MIN_SPEED, ROLLING_DRAG, SPINNER_BALL_KEEP, SUBSTEPS, TRANSIT_DECEL,
    TRANSIT_MAX_SPEED, TRANSIT_MIN_SPEED, V_MAX, WALL_RESTITUTION, WATCHDOG_KICK_SPEED,
    WATCHDOG_MIN_DISP, WATCHDOG_TIMEOUT_SECS,
};

pub const PLUNGER_REST_N: (f32, f32) = (0.938, 0.925);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhysStats {
    pub tunnels: u32,
    pub contain_fixes: u32,
    pub under_deck: u32,
    pub watchdog_kicks: u32,
    pub cradles: u32,
}

#[derive(Clone, Debug)]
pub struct World {
    pub balls: Vec<Ball>,
    pub colliders: Vec<Collider>,
    pub flippers: Vec<Flipper>,
    pub sensors: Vec<Sensor>,
    pub holes: Vec<Hole>,
    pub paths: Vec<TransitPath>,
    /// Upper mini-deck footprint polygon in physics world coordinates.
    pub footprint: Vec<Vec2>,
    /// Under-lane corridors `[min, max]` in physics world coordinates where a Lower ball is allowed inside `footprint`.
    pub under_lanes: Vec<[Vec2; 2]>,
    pub gravity_upper: f32,
    pub sim_time: f32,
    pub next_ball_id: BallId,
    pub stats: PhysStats,
    grid_lower: Grid,
    grid_upper: Grid,
    dynamic_lower: Vec<usize>,
    dynamic_upper: Vec<usize>,
    query_buf: Vec<usize>,
    cand_buf: Vec<usize>,
    stamp_buf: Vec<u32>,
    stamp_id: u32,
    impulsed_buf: Vec<bool>,
    dirty_static_grid: bool,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// Even-odd point-in-polygon check.
pub fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        let intersects = ((a.y > p.y) != (b.y > p.y))
            && (p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y + 1e-12) + a.x);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Signed distance to polygon boundary (positive = inside, negative = outside).
fn closest_poly_edge(p: Vec2, poly: &[Vec2]) -> (Vec2, Vec2) {
    let n = poly.len();
    let mut best_d2 = f32::MAX;
    let mut best_cp = poly[0];
    let mut best_n = Vec2::new(0.0, 1.0);
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let ab = b - a;
        let lsq = ab.len_sq();
        let t = if lsq > 1e-10 {
            ((p - a).dot(ab) / lsq).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let cp = a + ab * t;
        let d2 = p.dist_sq(cp);
        if d2 < best_d2 {
            best_d2 = d2;
            best_cp = cp;
            // Candidate inward normal pointing toward polygon centroid or perpendicular
            let e = ab.normalized();
            best_n = e.perp_left();
        }
    }
    (best_cp, best_n)
}

/// True iff ball center lies within the analytic outer cabinet hull (with `CONTAIN_INSET`).
#[inline]
pub fn inside_outer_hull(pos: Vec2) -> bool {
    let i = CONTAIN_INSET;
    if pos.x < 0.02 + i - 1e-4 || pos.x > 0.97 - i + 1e-4 || pos.y > 2.0 - i + 1e-4 {
        return false;
    }
    if pos.y < 0.485 {
        let d = pos.dist(Vec2::new(0.495, 0.485));
        if d > 0.475 - i + 1e-4 {
            return false;
        }
    }
    true
}

impl World {
    pub fn new() -> Self {
        Self {
            balls: Vec::new(),
            colliders: Vec::new(),
            flippers: Vec::new(),
            sensors: Vec::new(),
            holes: Vec::new(),
            paths: Vec::new(),
            footprint: Vec::new(),
            under_lanes: Vec::new(),
            gravity_upper: GRAVITY_UPPER,
            sim_time: 0.0,
            next_ball_id: 1,
            stats: PhysStats::default(),
            grid_lower: Grid::new(),
            grid_upper: Grid::new(),
            dynamic_lower: Vec::new(),
            dynamic_upper: Vec::new(),
            query_buf: Vec::with_capacity(64),
            cand_buf: Vec::with_capacity(64),
            stamp_buf: Vec::new(),
            stamp_id: 0,
            impulsed_buf: Vec::new(),
            dirty_static_grid: true,
        }
    }

    pub fn reset_stats(&mut self) {
        self.stats = PhysStats::default();
    }

    pub fn finalize(&mut self) {
        self.grid_lower.rebuild(&self.colliders, Deck::Lower);
        self.grid_upper.rebuild(&self.colliders, Deck::Upper);
        self.dynamic_lower.clear();
        self.dynamic_upper.clear();
        for (idx, c) in self.colliders.iter().enumerate() {
            if c.is_dynamic() {
                match c.deck {
                    Deck::Lower => self.dynamic_lower.push(idx),
                    Deck::Upper => self.dynamic_upper.push(idx),
                }
            }
        }
        self.stamp_buf.resize(self.colliders.len(), 0);
        self.impulsed_buf.resize(self.colliders.len(), false);
        self.dirty_static_grid = false;
    }

    fn next_stamp(&mut self) -> u32 {
        self.stamp_id = self.stamp_id.wrapping_add(1);
        if self.stamp_id == 0 {
            self.stamp_buf.fill(0);
            self.stamp_id = 1;
        }
        self.stamp_id
    }

    pub fn path_by_id(&self, id: PathId) -> Option<&TransitPath> {
        self.paths.iter().find(|p| p.id == id)
    }

    pub fn collider_by_id(&self, id: ColliderId) -> Option<&Collider> {
        self.colliders.iter().find(|c| c.id == id)
    }

    pub fn collider_by_id_mut(&mut self, id: ColliderId) -> Option<&mut Collider> {
        self.colliders.iter_mut().find(|c| c.id == id)
    }

    pub fn sensor_by_id(&self, id: u32) -> Option<&Sensor> {
        self.sensors.iter().find(|s| s.id == id)
    }

    pub fn sensor_by_id_mut(&mut self, id: u32) -> Option<&mut Sensor> {
        self.sensors.iter_mut().find(|s| s.id == id)
    }

    pub fn hole_by_id_mut(&mut self, id: u32) -> Option<&mut Hole> {
        self.holes.iter_mut().find(|h| h.id == id)
    }

    pub fn spawn_ball(&mut self, at: SpawnPoint) -> BallId {
        let id = self.next_ball_id;
        self.next_ball_id += 1;
        let ball = match at {
            SpawnPoint::Plunger => {
                Ball::new(id, n_to_world(PLUNGER_REST_N.0, PLUNGER_REST_N.1), Vec2::ZERO, BallMode::InPlunger)
            }
            SpawnPoint::Pos { deck, pos, vel } => {
                let mut b = Ball::new(id, pos, vel, BallMode::Free { deck });
                b.passed_plunger_gate = true;
                b
            }
        };
        self.balls.push(ball);
        id
    }

    /// Analytic containment invariant (§1.3). Must be a no-op in valid tests.
    fn contain(&mut self, ball: &mut Ball) {
        let i = CONTAIN_INSET;
        let mut fixed = false;

        if ball.pos.x < 0.02 + i {
            ball.pos.x = 0.02 + i;
            if ball.vel.x < 0.0 {
                ball.vel.x = -ball.vel.x * WALL_RESTITUTION;
            }
            fixed = true;
        } else if ball.pos.x > 0.97 - i {
            ball.pos.x = 0.97 - i;
            if ball.vel.x > 0.0 {
                ball.vel.x = -ball.vel.x * WALL_RESTITUTION;
            }
            fixed = true;
        }
        if ball.pos.y > 2.0 - i {
            ball.pos.y = 2.0 - i;
            if ball.vel.y > 0.0 {
                ball.vel.y = -ball.vel.y * WALL_RESTITUTION;
            }
            fixed = true;
        }
        if ball.pos.y < 0.485 {
            let c = Vec2::new(0.495, 0.485);
            let max_r = 0.475 - i;
            let d_vec = ball.pos - c;
            let d = d_vec.len();
            if d > max_r && d > 1e-6 {
                let n = d_vec * (1.0 / d);
                ball.pos = c + n * max_r;
                let vn = ball.vel.dot(n);
                if vn > 0.0 {
                    ball.vel -= n * ((1.0 + WALL_RESTITUTION) * vn);
                }
                fixed = true;
            }
        }

        // Upper-deck balls are also clamped to their footprint polygon inset by i.
        if let BallMode::Free { deck: Deck::Upper } = ball.mode {
            if self.footprint.len() >= 3 && !point_in_poly(ball.pos, &self.footprint) {
                let (cp, mut n_in) = closest_poly_edge(ball.pos, &self.footprint);
                // Orient n_in strictly inward using a tiny step test
                if !point_in_poly(cp + n_in * 0.005, &self.footprint) {
                    n_in = -n_in;
                }
                ball.pos = cp + n_in * i;
                let vn = ball.vel.dot(n_in);
                if vn < 0.0 {
                    ball.vel -= n_in * ((1.0 + WALL_RESTITUTION) * vn);
                }
                fixed = true;
            }
        }

        if fixed {
            self.stats.contain_fixes += 1;
        }
    }

    fn is_in_under_lane(&self, pos: Vec2) -> bool {
        self.under_lanes.iter().any(|&[mn, mx]| {
            pos.x >= mn.x && pos.x <= mx.x && pos.y >= mn.y && pos.y <= mx.y
        })
    }

    pub fn apply_cmd(&mut self, cmd: PhysCmd, events: &mut Vec<PhysEvent>) {
        match cmd {
            PhysCmd::FlipperTarget { side, up } => {
                for fl in &mut self.flippers {
                    if fl.side == side {
                        fl.target_up = up;
                    }
                }
            }
            PhysCmd::LockFlippers(locked) => {
                for fl in &mut self.flippers {
                    fl.locked = locked;
                    if locked {
                        fl.target_up = false;
                    }
                }
            }
            PhysCmd::Nudge(side) => {
                let sx = match side {
                    Side::Left => NUDGE_DV_X,
                    Side::Right => -NUDGE_DV_X,
                };
                for b in &mut self.balls {
                    if matches!(b.mode, BallMode::Free { .. }) {
                        b.vel += Vec2::new(sx, NUDGE_DV_Y);
                        b.vel = b.vel.clamp_len(V_MAX);
                    }
                }
            }
            PhysCmd::NudgeUp => {
                for b in &mut self.balls {
                    if matches!(b.mode, BallMode::Free { .. }) {
                        b.vel += Vec2::new(0.0, NUDGE_UP_DV_Y);
                        b.vel = b.vel.clamp_len(V_MAX);
                    }
                }
            }
            PhysCmd::PlungerRelease(power) => {
                let p = power.clamp(0.0, 1.0);
                let speed = PLUNGER_V_MIN + PLUNGER_V_RANGE * p;
                for b in &mut self.balls {
                    if matches!(b.mode, BallMode::InPlunger) {
                        b.mode = BallMode::Free { deck: Deck::Lower };
                        b.vel = Vec2::new(0.0, -speed);
                        b.prev_pos = b.pos;
                        b.watchdog_anchor = b.pos;
                        b.watchdog_timer = 0.0;
                        events.push(PhysEvent::PlungerLaunch {
                            ball: b.id,
                            power: p,
                            pos: b.pos,
                        });
                    }
                }
            }
            PhysCmd::SetGate { sensor, open } => {
                if let Some(s) = self.sensor_by_id_mut(sensor) {
                    if let SensorKind::RampMouth { gate_open, .. } = &mut s.kind {
                        *gate_open = open;
                    }
                }
            }
            PhysCmd::SetTarget { collider, up } => {
                if let Some(c_idx) = self.colliders.iter().position(|c| c.id == collider) {
                    if up {
                        let deck = self.colliders[c_idx].deck;
                        let shape = self.colliders[c_idx].shape;
                        let blocked = self.balls.iter().any(|b| {
                            matches!(b.mode, BallMode::Free { deck: bd } if bd == deck) && {
                                let (cp, thick) = crate::physics::collide::closest_point(b.pos, shape);
                                b.pos.dist(cp) < BALL_R + thick + 0.008
                            }
                        });
                        if blocked {
                            self.colliders[c_idx].pending_up = true;
                        } else {
                            let c = &mut self.colliders[c_idx];
                            c.enabled = true;
                            c.target_down = false;
                            c.pending_up = false;
                        }
                    } else {
                        let c = &mut self.colliders[c_idx];
                        c.enabled = false;
                        c.target_down = true;
                        c.pending_up = false;
                    }
                }
            }
            PhysCmd::SetDoor { collider, open } => {
                if let Some(c) = self.collider_by_id_mut(collider) {
                    if c.enabled == open {
                        c.flash_timer = 0.6;
                    }
                    c.enabled = !open;
                }
            }
            PhysCmd::SetKickback { sensor, armed } => {
                if let Some(s) = self.sensor_by_id_mut(sensor) {
                    if let SensorKind::Kickback { armed: a, .. } = &mut s.kind {
                        *a = armed;
                    }
                }
            }
            PhysCmd::SetDiverter { sensor, open } => {
                if let Some(s) = self.sensor_by_id_mut(sensor) {
                    if let SensorKind::Diverter { open: o, .. } = &mut s.kind {
                        *o = open;
                    }
                }
            }
            PhysCmd::SetShieldPeriod { collider, period } => {
                if let Some(c) = self.collider_by_id_mut(collider) {
                    if let ColliderKind::MovingShield { period: p, .. } = &mut c.kind {
                        *p = period;
                    }
                }
            }
            PhysCmd::Eject { hole, vel } => {
                let mut ejected_pos = None;
                for b in &mut self.balls {
                    if let BallMode::Captured { hole: h, .. } = b.mode {
                        if h == hole {
                            if let Some(hl) = self.holes.iter().find(|x| x.id == hole) {
                                b.mode = BallMode::Free { deck: hl.deck };
                                b.pos = hl.c + vel.normalized_or(Vec2::new(0.0, 1.0)) * (hl.r + 0.008);
                                b.prev_pos = b.pos;
                                b.vel = vel;
                                b.watchdog_anchor = b.pos;
                                b.watchdog_timer = 0.0;
                                b.cradled = false;
                                b.cradle_counted = false;
                                ejected_pos = Some(hl.id);
                            }
                        }
                    }
                }
                if let Some(hid) = ejected_pos {
                    if let Some(hl) = self.hole_by_id_mut(hid) {
                        hl.cooldown = 0.65;
                    }
                }
            }
            PhysCmd::Route { hole, path } => {
                if let Some((to_deck, start_pos, deck_from)) = self
                    .path_by_id(path)
                    .map(|p| (p.exit_deck, p.sample_at(0.0).pos, self.holes.iter().find(|h| h.id == hole).map(|h| h.deck).unwrap_or(Deck::Upper)))
                {
                    for b in &mut self.balls {
                        if let BallMode::Captured { hole: h, .. } = b.mode {
                            if h == hole {
                                b.mode = BallMode::Transit { path, s: 0.0, speed: 1.65, to: to_deck };
                                b.pos = start_pos;
                                b.prev_pos = start_pos;
                                b.vel = Vec2::ZERO;
                                b.cradled = false;
                                b.cradle_counted = false;
                                events.push(PhysEvent::TransitStart {
                                    ball: b.id,
                                    path,
                                    pos: start_pos,
                                    deck: deck_from,
                                });
                            }
                        }
                    }
                    if let Some(hl) = self.hole_by_id_mut(hole) {
                        hl.cooldown = 0.65;
                    }
                }
            }
            PhysCmd::SpawnBall { at } => {
                self.spawn_ball(at);
            }
            PhysCmd::ReleaseCaptured { hole } => {
                let mut vel_opt = None;
                if let Some(hl) = self.holes.iter().find(|h| h.id == hole) {
                    vel_opt = Some(hl.eject_vel);
                }
                if let Some(vel) = vel_opt {
                    self.apply_cmd(PhysCmd::Eject { hole, vel }, events);
                }
            }
        }
    }

    pub fn step(&mut self, cmds: &[PhysCmd], events: &mut Vec<PhysEvent>) {
        if self.dirty_static_grid {
            self.finalize();
        }
        for &cmd in cmds {
            self.apply_cmd(cmd, events);
        }
        for _ in 0..SUBSTEPS {
            self.substep(DT, events);
        }
    }

    fn substep(&mut self, dt: f32, events: &mut Vec<PhysEvent>) {
        self.sim_time += dt;

        // Advance dynamic colliders & visual drop-target / flash timers
        for ci in 0..self.colliders.len() {
            if self.colliders[ci].pending_up {
                let deck = self.colliders[ci].deck;
                let shape = self.colliders[ci].shape;
                let blocked = self.balls.iter().any(|b| {
                    matches!(b.mode, BallMode::Free { deck: bd } if bd == deck) && {
                        let (cp, thick) = crate::physics::collide::closest_point(b.pos, shape);
                        b.pos.dist(cp) < BALL_R + thick + 0.008
                    }
                });
                if !blocked {
                    let c = &mut self.colliders[ci];
                    c.enabled = true;
                    c.target_down = false;
                    c.pending_up = false;
                }
            }
            let c = &mut self.colliders[ci];
            if c.is_dynamic() {
                if let Some(hit_pos) = c.update_dynamic(self.sim_time, dt) {
                    events.push(PhysEvent::Hit {
                        collider: c.id,
                        ball: 0,
                        speed: c.kin_vel.abs().max(1.2),
                        pos: hit_pos,
                        deck: c.deck,
                    });
                }
            } else {
                c.tick_visual(dt);
            }
        }

        // Advance flippers
        for fl in &mut self.flippers {
            fl.advance(dt);
        }

        // Tick hole cooldowns
        for h in &mut self.holes {
            if h.cooldown > 0.0 {
                h.cooldown = (h.cooldown - dt).max(0.0);
            }
        }

        // Advance spinners
        for s in &mut self.sensors {
            if let SensorKind::Spinner { angle, ang_vel, half_turns_accum, .. } = &mut s.kind {
                if ang_vel.abs() > 0.05 {
                    let da = *ang_vel * dt;
                    *angle += da;
                    *ang_vel *= (1.0 - 1.35 * dt).max(0.0);
                    *half_turns_accum += da.abs();
                    let pi = core::f32::consts::PI;
                    if *half_turns_accum >= pi {
                        let ticks = (*half_turns_accum / pi) as u32;
                        *half_turns_accum -= ticks as f32 * pi;
                        let pos = match s.shape {
                            Shape::Segment { a, b, .. } => a.lerp(b, 0.5),
                            Shape::Circle { c, .. } | Shape::Arc { c, .. } => c,
                        };
                        events.push(PhysEvent::Spin {
                            spinner: s.id,
                            ticks,
                            pos,
                            deck: s.deck,
                        });
                    }
                } else {
                    *ang_vel = 0.0;
                }
            }
        }

        let mut drained_ids: Vec<(BallId, Vec2)> = Vec::new();
        let ball_count = self.balls.len();

        for bi in 0..ball_count {
            let mode = self.balls[bi].mode;
            match mode {
                BallMode::InPlunger => {
                    let rest = n_to_world(PLUNGER_REST_N.0, PLUNGER_REST_N.1);
                    self.balls[bi].pos = rest;
                    self.balls[bi].prev_pos = rest;
                    self.balls[bi].vel = Vec2::ZERO;
                    continue;
                }
                BallMode::Captured { hole, t } => {
                    self.balls[bi].mode = BallMode::Captured { hole, t: t + dt };
                    self.balls[bi].vel = Vec2::ZERO;
                    continue;
                }
                BallMode::Transit { path, s, speed, to } => {
                    let Some(tp) = self.paths.iter().find(|p| p.id == path) else {
                        continue;
                    };
                    let new_speed = match tp.fixed_duration {
                        Some(dur) => (tp.total_len / dur.max(0.05)).clamp(0.4, 3.2),
                        None => (speed - TRANSIT_DECEL * dt).clamp(TRANSIT_MIN_SPEED, TRANSIT_MAX_SPEED),
                    };
                    let new_s = s + new_speed * dt;
                    if new_s >= tp.total_len {
                        let end_pos = tp.end_pos();
                        let exit_vel = tp.exit_vel;
                        let from = if to == Deck::Upper { Deck::Lower } else { Deck::Upper };
                        self.balls[bi].mode = BallMode::Free { deck: to };
                        self.balls[bi].pos = end_pos;
                        self.balls[bi].prev_pos = end_pos;
                        self.balls[bi].vel = exit_vel;
                        self.balls[bi].last_sensor = None;
                        self.balls[bi].watchdog_anchor = end_pos;
                        self.balls[bi].watchdog_timer = 0.0;
                        self.balls[bi].cradled = false;
                        self.balls[bi].cradle_counted = false;
                        events.push(PhysEvent::DeckChange {
                            ball: self.balls[bi].id,
                            from,
                            to,
                            via: path,
                            pos: end_pos,
                        });
                    } else {
                        let smp = tp.sample_at(new_s);
                        self.balls[bi].prev_pos = self.balls[bi].pos;
                        self.balls[bi].pos = smp.pos;
                        self.balls[bi].mode = BallMode::Transit {
                            path,
                            s: new_s,
                            speed: new_speed,
                            to,
                        };
                    }
                    continue;
                }
                BallMode::Free { deck } => {
                    let g = match deck {
                        Deck::Lower => GRAVITY_LOWER,
                        Deck::Upper => self.gravity_upper,
                    };

                    // Clamp BEFORE integrating (§1.2)
                    {
                        let b = &mut self.balls[bi];
                        b.vel.y += g * dt;
                        b.vel = b.vel * (1.0 - ROLLING_DRAG * dt);
                        b.vel = b.vel.clamp_len(V_MAX);
                        b.prev_pos = b.pos;
                        b.pos += b.vel * dt;
                    }

                    // Swept broadphase query (no 64-cap, stamped dedup)
                    let prev_pos = self.balls[bi].prev_pos;
                    let cur_pos = self.balls[bi].pos;
                    let cur_vel = self.balls[bi].vel;
                    let mark = self.next_stamp();
                    match deck {
                        Deck::Lower => {
                            self.grid_lower.query_swept(
                                prev_pos,
                                cur_pos,
                                BALL_R + 0.01,
                                &mut self.stamp_buf,
                                mark,
                                &mut self.query_buf,
                            );
                            self.cand_buf.clear();
                            self.cand_buf.extend_from_slice(&self.query_buf);
                            self.cand_buf.extend_from_slice(&self.dynamic_lower);
                        }
                        Deck::Upper => {
                            self.grid_upper.query_swept(
                                prev_pos,
                                cur_pos,
                                BALL_R + 0.01,
                                &mut self.stamp_buf,
                                mark,
                                &mut self.query_buf,
                            );
                            self.cand_buf.clear();
                            self.cand_buf.extend_from_slice(&self.query_buf);
                            self.cand_buf.extend_from_slice(&self.dynamic_upper);
                        }
                    }

                    // Always-on pass-through monitor (§1.2): detect proper crossing of any solid segment
                    for &ci in &self.cand_buf {
                        let col = &self.colliders[ci];
                        if col.is_solid_for_tunnel_check() {
                            if let Shape::Segment { a, b, .. } = col.shape {
                                if segments_properly_cross(prev_pos, cur_pos, a, b) {
                                    self.stats.tunnels += 1;
                                }
                            }
                        } else if col.enabled {
                            if let (Some(allow_dir), Shape::Segment { a, b, .. }) = (col.one_way, col.shape) {
                                if cur_vel.dot(allow_dir) <= 0.0
                                    && segments_properly_cross(prev_pos, cur_pos, a, b)
                                {
                                    self.stats.tunnels += 1;
                                }
                            }
                        }
                    }

                    // Multi-pass position projection + single impulse per collider
                    for &ci in &self.cand_buf {
                        self.impulsed_buf[ci] = false;
                    }
                    let mut fl_impulsed = [false; 8];
                    let mut touching_cradle_any = false;

                    for pass in 0..COLLISION_PASSES {
                        let mut any = false;
                        for &ci in &self.cand_buf {
                            let apply_imp = pass == 0 || !self.impulsed_buf[ci];
                            let (proj, hit_spd, gate_passed) = resolve_ball_collider_pass(
                                &mut self.balls[bi],
                                &mut self.colliders[ci],
                                apply_imp,
                            );
                            if gate_passed {
                                events.push(PhysEvent::GatePass {
                                    collider: self.colliders[ci].id,
                                    ball: self.balls[bi].id,
                                    pos: self.balls[bi].pos,
                                    deck,
                                });
                            }
                            if proj {
                                any = true;
                                if apply_imp && hit_spd.is_some() {
                                    self.impulsed_buf[ci] = true;
                                }
                                if let Some(speed) = hit_spd {
                                    events.push(PhysEvent::Hit {
                                        collider: self.colliders[ci].id,
                                        ball: self.balls[bi].id,
                                        speed,
                                        pos: self.balls[bi].pos,
                                        deck,
                                    });
                                }
                            }
                        }

                        for (fi, fl) in self.flippers.iter().enumerate() {
                            if fl.deck != deck {
                                continue;
                            }
                            let already = fi < fl_impulsed.len() && fl_impulsed[fi];
                            let apply_imp = pass == 0 || !already;
                            let (proj, hit_spd, cradle_touch) = resolve_ball_flipper_pass(
                                &mut self.balls[bi],
                                fl,
                                dt,
                                apply_imp,
                            );
                            if cradle_touch {
                                touching_cradle_any = true;
                            }
                            if proj {
                                any = true;
                                if apply_imp && hit_spd.is_some() && fi < fl_impulsed.len() {
                                    fl_impulsed[fi] = true;
                                }
                                if let Some(speed) = hit_spd {
                                    events.push(PhysEvent::FlipperHit {
                                        flipper: fl.id,
                                        ball: self.balls[bi].id,
                                        speed,
                                        pos: self.balls[bi].pos,
                                        deck,
                                    });
                                }
                            }
                        }

                        if !any {
                            break;
                        }
                    }

                    // Keep speed clamped after impulses
                    self.balls[bi].vel = self.balls[bi].vel.clamp_len(V_MAX);

                    // Analytic containment invariant (§1.3)
                    let mut b_tmp = self.balls[bi].clone();
                    self.contain(&mut b_tmp);
                    self.balls[bi] = b_tmp;

                    // Under-deck invariant (§1.5): Deck::Lower ball must never be inside mini-deck footprint unless in an under-lane
                    if deck == Deck::Lower && self.footprint.len() >= 3 {
                        let p = self.balls[bi].pos;
                        if point_in_poly(p, &self.footprint) && !self.is_in_under_lane(p) {
                            self.stats.under_deck += 1;
                        }
                    }

                    // Cradle tracking & watchdog (skipped while cradled, §1.6)
                    let b = &mut self.balls[bi];
                    if touching_cradle_any && b.vel.len() < CRADLE_SPEED {
                        b.cradled = true;
                        b.watchdog_anchor = b.pos;
                        b.watchdog_timer = 0.0;
                        if !b.cradle_counted {
                            b.cradle_counted = true;
                            self.stats.cradles += 1;
                        }
                    } else if !touching_cradle_any || b.vel.len() > CRADLE_SPEED * 2.5 {
                        b.cradled = false;
                        if !touching_cradle_any {
                            b.cradle_counted = false;
                        }
                    }

                    if !b.cradled {
                        if b.pos.dist(b.watchdog_anchor) >= WATCHDOG_MIN_DISP {
                            b.watchdog_anchor = b.pos;
                            b.watchdog_timer = 0.0;
                        } else {
                            b.watchdog_timer += dt;
                            if b.watchdog_timer >= WATCHDOG_TIMEOUT_SECS {
                                let target = match deck {
                                    Deck::Lower => Vec2::new(0.45, 1.35),
                                    Deck::Upper => Vec2::new(0.45, 0.56),
                                };
                                let to_center = (target - b.pos).normalized_or(Vec2::new(-0.3, 1.0));
                                let kick_dir = (to_center + Vec2::new(0.0, 0.35)).normalized();
                                b.vel = kick_dir * WATCHDOG_KICK_SPEED;
                                b.watchdog_anchor = b.pos;
                                b.watchdog_timer = 0.0;
                                self.stats.watchdog_kicks += 1;
                            }
                        }
                    }

                    // Sensors
                    let mut entered_sensor = None;
                    for s_idx in 0..self.sensors.len() {
                        if self.sensors[s_idx].deck != deck {
                            continue;
                        }
                        if !self.sensors[s_idx].contains_ball(b.pos, BALL_R) {
                            continue;
                        }
                        let sid = self.sensors[s_idx].id;
                        if b.last_sensor == Some(sid) {
                            continue;
                        }
                        entered_sensor = Some(sid);
                        let kind = self.sensors[s_idx].kind;
                        match kind {
                            SensorKind::Rollover | SensorKind::Orbit { .. } => {
                                events.push(PhysEvent::SensorEnter {
                                    sensor: sid,
                                    ball: b.id,
                                    pos: b.pos,
                                    deck,
                                });
                            }
                            SensorKind::PlungerGate => {
                                if b.vel.y < -0.11 {
                                    b.passed_plunger_gate = true;
                                    events.push(PhysEvent::SensorEnter {
                                        sensor: sid,
                                        ball: b.id,
                                        pos: b.pos,
                                        deck,
                                    });
                                }
                            }
                            SensorKind::Drain => {
                                drained_ids.push((b.id, b.pos));
                            }
                            SensorKind::UpperDrain { return_path } => {
                                if let Some(tp) = self.paths.iter().find(|p| p.id == return_path) {
                                    b.mode = BallMode::Transit {
                                        path: return_path,
                                        s: 0.0,
                                        speed: 1.50,
                                        to: tp.exit_deck,
                                    };
                                    events.push(PhysEvent::UpperDrained {
                                        ball: b.id,
                                        pos: b.pos,
                                    });
                                    events.push(PhysEvent::TransitStart {
                                        ball: b.id,
                                        path: return_path,
                                        pos: b.pos,
                                        deck,
                                    });
                                }
                            }
                            SensorKind::RampMouth { path, alt_path, v_min, dir, gate_open } => {
                                let n_in = dir.normalized_or(Vec2::new(0.0, -1.0));
                                let approach = b.vel.dot(n_in);
                                let req = v_min.max(RAMP_MIN_SPEED);
                                if approach > 0.2 {
                                    if approach >= req && gate_open {
                                        if let Some(tp) = self.paths.iter().find(|p| p.id == path) {
                                            b.mode = BallMode::Transit {
                                                path,
                                                s: 0.0,
                                                speed: approach.clamp(TRANSIT_MIN_SPEED, TRANSIT_MAX_SPEED),
                                                to: tp.exit_deck,
                                            };
                                            events.push(PhysEvent::TransitStart {
                                                ball: b.id,
                                                path,
                                                pos: b.pos,
                                                deck,
                                            });
                                            events.push(PhysEvent::SensorEnter {
                                                sensor: sid,
                                                ball: b.id,
                                                pos: b.pos,
                                                deck,
                                            });
                                        }
                                    } else if let Some(alt_id) = alt_path {
                                        if approach >= RAMP_MIN_SPEED {
                                            if let Some(tp) = self.paths.iter().find(|p| p.id == alt_id) {
                                                b.mode = BallMode::Transit {
                                                    path: alt_id,
                                                    s: 0.0,
                                                    speed: approach.clamp(TRANSIT_MIN_SPEED, TRANSIT_MAX_SPEED),
                                                    to: tp.exit_deck,
                                                };
                                                events.push(PhysEvent::TransitStart {
                                                    ball: b.id,
                                                    path: alt_id,
                                                    pos: b.pos,
                                                    deck,
                                                });
                                                events.push(PhysEvent::SensorEnter {
                                                    sensor: sid,
                                                    ball: b.id,
                                                    pos: b.pos,
                                                    deck,
                                                });
                                            }
                                        } else {
                                            // Slow ball continues to the chute's physical rubber backstop (§1.4)
                                            events.push(PhysEvent::RampReject {
                                                sensor: sid,
                                                ball: b.id,
                                                pos: b.pos,
                                                deck,
                                            });
                                        }
                                    } else {
                                        // Slow or closed ramp: no invisible bounce, let physical backstop handle it (§1.4)
                                        events.push(PhysEvent::RampReject {
                                            sensor: sid,
                                            ball: b.id,
                                            pos: b.pos,
                                            deck,
                                        });
                                    }
                                }
                            }
                            SensorKind::Diverter { path, dir, open } => {
                                let approach = b.vel.dot(dir.normalized_or(Vec2::new(-1.0, 0.0)));
                                if open && approach > 0.34 {
                                    if let Some(tp) = self.paths.iter().find(|p| p.id == path) {
                                        b.mode = BallMode::Transit {
                                            path,
                                            s: 0.0,
                                            speed: approach.clamp(TRANSIT_MIN_SPEED, TRANSIT_MAX_SPEED),
                                            to: tp.exit_deck,
                                        };
                                        events.push(PhysEvent::TransitStart {
                                            ball: b.id,
                                            path,
                                            pos: b.pos,
                                            deck,
                                        });
                                        events.push(PhysEvent::SensorEnter {
                                            sensor: sid,
                                            ball: b.id,
                                            pos: b.pos,
                                            deck,
                                        });
                                    }
                                }
                            }
                            SensorKind::Spinner { .. } => {
                                let spd = b.vel.len();
                                if let SensorKind::Spinner { ang_vel, .. } = &mut self.sensors[s_idx].kind {
                                    *ang_vel = (*ang_vel + spd * 12.5).clamp(-65.0, 65.0);
                                }
                                b.vel = b.vel * SPINNER_BALL_KEEP;
                                events.push(PhysEvent::SensorEnter {
                                    sensor: sid,
                                    ball: b.id,
                                    pos: b.pos,
                                    deck,
                                });
                            }
                            SensorKind::Kickback { vel, armed } => {
                                if armed && b.vel.y > 0.0 {
                                    b.vel = vel;
                                    if let SensorKind::Kickback { armed: a, .. } = &mut self.sensors[s_idx].kind {
                                        *a = false;
                                    }
                                    events.push(PhysEvent::KickbackFired {
                                        sensor: sid,
                                        ball: b.id,
                                        pos: b.pos,
                                        deck,
                                    });
                                }
                            }
                        }
                        break;
                    }
                    if entered_sensor.is_some() {
                        b.last_sensor = entered_sensor;
                    } else if let Some(prev_sid) = b.last_sensor {
                        let still_in = self
                            .sensors
                            .iter()
                            .find(|s| s.id == prev_sid)
                            .is_some_and(|s| s.contains_ball(b.pos, BALL_R));
                        if !still_in {
                            b.last_sensor = None;
                        }
                    }

                    // Holes (only if still Free)
                    if matches!(b.mode, BallMode::Free { .. }) {
                        for h in &mut self.holes {
                            if h.deck != deck || h.cooldown > 0.0 {
                                continue;
                            }
                            let cap_r = (h.r - 0.3 * BALL_R).max(0.012);
                            if b.pos.dist_sq(h.c) <= cap_r * cap_r && b.vel.len() < h.v_cap {
                                if let Some(route_id) = h.route_path {
                                    if let Some(tp) = self.paths.iter().find(|p| p.id == route_id) {
                                        b.mode = BallMode::Transit {
                                            path: route_id,
                                            s: 0.0,
                                            speed: 1.65,
                                            to: tp.exit_deck,
                                        };
                                        b.pos = h.c;
                                        b.vel = Vec2::ZERO;
                                        h.cooldown = 0.5;
                                        events.push(PhysEvent::Captured {
                                            hole: h.id,
                                            ball: b.id,
                                            pos: h.c,
                                            deck,
                                        });
                                        events.push(PhysEvent::TransitStart {
                                            ball: b.id,
                                            path: route_id,
                                            pos: h.c,
                                            deck,
                                        });
                                    }
                                } else {
                                    b.mode = BallMode::Captured { hole: h.id, t: 0.0 };
                                    b.pos = h.c;
                                    b.vel = Vec2::ZERO;
                                    events.push(PhysEvent::Captured {
                                        hole: h.id,
                                        ball: b.id,
                                        pos: h.c,
                                        deck,
                                    });
                                }
                                break;
                            }
                        }
                    }
                }
            }
        }

        // Ball–ball collisions (same deck, free balls only)
        let n_balls = self.balls.len();
        for i in 0..n_balls {
            let BallMode::Free { deck: di } = self.balls[i].mode else { continue };
            for j in (i + 1)..n_balls {
                let BallMode::Free { deck: dj } = self.balls[j].mode else { continue };
                if di != dj {
                    continue;
                }
                let d_vec = self.balls[j].pos - self.balls[i].pos;
                let min_d = 2.0 * BALL_R;
                let d_sq = d_vec.len_sq();
                if d_sq < min_d * min_d && d_sq > 1e-10 {
                    let d = d_sq.sqrt();
                    let n = d_vec * (1.0 / d);
                    let overlap = 0.5 * (min_d - d);
                    self.balls[i].pos -= n * overlap;
                    self.balls[j].pos += n * overlap;
                    let rel_v = self.balls[j].vel - self.balls[i].vel;
                    let vn = rel_v.dot(n);
                    if vn < 0.0 {
                        let imp = 0.5 * (1.0 + BALL_BALL_RESTITUTION) * (-vn);
                        self.balls[i].vel -= n * imp;
                        self.balls[j].vel += n * imp;
                    }
                }
            }
        }

        // Remove drained balls and emit events
        for (bid, pos) in drained_ids {
            self.balls.retain(|b| b.id != bid);
            events.push(PhysEvent::Drained { ball: bid, pos });
        }
    }

    /// Deterministic FNV-1a state hash for replay determinism tests.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mix = |h: &mut u64, bits: u32| {
            *h ^= bits as u64;
            *h = h.wrapping_mul(0x100000001b3);
        };
        mix(&mut h, self.sim_time.to_bits());
        mix(&mut h, self.balls.len() as u32);
        for b in &self.balls {
            mix(&mut h, b.id);
            mix(&mut h, b.pos.x.to_bits());
            mix(&mut h, b.pos.y.to_bits());
            mix(&mut h, b.vel.x.to_bits());
            mix(&mut h, b.vel.y.to_bits());
            let tag = match b.mode {
                BallMode::Free { deck: Deck::Lower } => 1,
                BallMode::Free { deck: Deck::Upper } => 2,
                BallMode::Transit { path, .. } => 100 + path,
                BallMode::Captured { hole, .. } => 200 + hole,
                BallMode::InPlunger => 3,
            };
            mix(&mut h, tag);
        }
        for fl in &self.flippers {
            mix(&mut h, fl.id);
            mix(&mut h, fl.angle.to_bits());
            mix(&mut h, fl.omega.to_bits());
        }
        for c in &self.colliders {
            mix(&mut h, c.id);
            mix(&mut h, u32::from(c.enabled));
        }
        h
    }
}
