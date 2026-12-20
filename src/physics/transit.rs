use crate::physics::{Deck, Vec2};

pub type PathId = u32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathStyle {
    AcrylicRamp,
    Wireform { wires: u8 },
    Subway,
    Lift,
    Helix { turns: f32, radius: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathSample {
    pub pos: Vec2,
    pub height: f32,
    pub s: f32,
    pub tangent: Vec2,
    pub dz_ds: f32,
}

#[derive(Clone, Debug)]
pub struct TransitPath {
    pub id: PathId,
    pub pts: Vec<Vec2>,
    pub heights: Vec<f32>,
    pub exit_deck: Deck,
    pub exit_vel: Vec2,
    pub style: PathStyle,
    pub samples: Vec<PathSample>,
    pub total_len: f32,
    pub fixed_duration: Option<f32>,
}

impl TransitPath {
    pub fn new(
        id: PathId,
        pts: Vec<Vec2>,
        heights: Vec<f32>,
        exit_deck: Deck,
        exit_vel: Vec2,
        style: PathStyle,
    ) -> Self {
        let mut p = Self {
            id,
            pts,
            heights,
            exit_deck,
            exit_vel,
            style,
            samples: Vec::new(),
            total_len: 0.0,
            fixed_duration: None,
        };
        p.rebuild_samples();
        p
    }

    pub fn with_fixed_duration(mut self, secs: f32) -> Self {
        self.fixed_duration = Some(secs);
        self
    }

    /// Centripetal Catmull-Rom spline sampling at ~0.01 W spacing.
    pub fn rebuild_samples(&mut self) {
        self.samples.clear();
        let n = self.pts.len();
        if n < 2 {
            self.total_len = 0.0;
            return;
        }
        let mut raw: Vec<(Vec2, f32)> = Vec::new();
        for i in 0..(n - 1) {
            let p1 = self.pts[i];
            let p2 = self.pts[i + 1];
            let p0 = if i > 0 { self.pts[i - 1] } else { p1 * 2.0 - p2 };
            let p3 = if i + 2 < n { self.pts[i + 2] } else { p2 * 2.0 - p1 };

            let h1 = self.heights[i];
            let h2 = self.heights[i + 1];
            let h0 = if i > 0 { self.heights[i - 1] } else { h1 * 2.0 - h2 };
            let h3 = if i + 2 < n { self.heights[i + 2] } else { h2 * 2.0 - h1 };

            let seg_len = p1.dist(p2).max((h2 - h1).abs()).max(0.01);
            let steps = ((seg_len / 0.008).ceil() as usize).clamp(4, 64);
            for k in 0..steps {
                let u = k as f32 / steps as f32;
                let (pos, h) = catmull_rom_centripetal(p0, p1, p2, p3, h0, h1, h2, h3, u);
                raw.push((pos, h));
            }
        }
        raw.push((self.pts[n - 1], self.heights[n - 1]));

        let mut s_acc = 0.0;
        self.samples.reserve(raw.len());
        for i in 0..raw.len() {
            let (pos, h) = raw[i];
            if i > 0 {
                let (prev_p, prev_h) = raw[i - 1];
                let dp = pos.dist(prev_p);
                let dh = (h - prev_h).abs();
                s_acc += (dp * dp + dh * dh).sqrt().max(1e-5);
            }
            self.samples.push(PathSample {
                pos,
                height: h,
                s: s_acc,
                tangent: Vec2::new(1.0, 0.0),
                dz_ds: 0.0,
            });
        }
        self.total_len = s_acc;

        let m = self.samples.len();
        for i in 0..m {
            let i0 = i.saturating_sub(1);
            let i1 = (i + 1).min(m - 1);
            let dp = self.samples[i1].pos - self.samples[i0].pos;
            let ds = (self.samples[i1].s - self.samples[i0].s).max(1e-5);
            let dh = self.samples[i1].height - self.samples[i0].height;
            self.samples[i].tangent = dp.normalized_or(Vec2::new(0.0, -1.0));
            self.samples[i].dz_ds = dh / ds;
        }
    }

    pub fn sample_at(&self, s: f32) -> PathSample {
        if self.samples.is_empty() {
            return PathSample {
                pos: Vec2::ZERO,
                height: 0.0,
                s: 0.0,
                tangent: Vec2::new(0.0, 1.0),
                dz_ds: 0.0,
            };
        }
        let sc = s.clamp(0.0, self.total_len);
        if sc <= self.samples[0].s {
            return self.samples[0];
        }
        let last = self.samples[self.samples.len() - 1];
        if sc >= last.s {
            return last;
        }
        let idx = self.samples.partition_point(|smp| smp.s < sc);
        let a = self.samples[idx - 1];
        let b = self.samples[idx];
        let t = ((sc - a.s) / (b.s - a.s).max(1e-6)).clamp(0.0, 1.0);
        PathSample {
            pos: a.pos.lerp(b.pos, t),
            height: a.height + (b.height - a.height) * t,
            s: sc,
            tangent: a.tangent.lerp(b.tangent, t).normalized_or(a.tangent),
            dz_ds: a.dz_ds + (b.dz_ds - a.dz_ds) * t,
        }
    }

    /// Returns 2D position and height including helical offset if style is Helix.
    pub fn sample_3d_pos(&self, s: f32) -> (Vec2, f32) {
        let smp = self.sample_at(s);
        if let PathStyle::Helix { turns, radius } = self.style {
            // Apply helix strictly along the vertical climb segment (between 0.08 and 0.80 of path)
            let u = (s / self.total_len.max(1e-4)).clamp(0.0, 1.0);
            if u < 0.78 {
                let hu = (u / 0.78).clamp(0.0, 1.0);
                let env = (hu * core::f32::consts::PI).sin().powf(0.45);
                let ang = hu * turns * core::f32::consts::TAU;
                let off = Vec2::new(ang.cos() * radius * env, ang.sin() * radius * 0.35 * env);
                return (smp.pos + off, smp.height);
            }
        }
        (smp.pos, smp.height)
    }

    pub fn end_pos(&self) -> Vec2 {
        self.pts.last().copied().unwrap_or(Vec2::ZERO)
    }

    pub fn end_height(&self) -> f32 {
        self.heights.last().copied().unwrap_or(0.0)
    }
}

#[allow(clippy::too_many_arguments)]
fn catmull_rom_centripetal(
    p0: Vec2,
    p1: Vec2,
    p2: Vec2,
    p3: Vec2,
    h0: f32,
    h1: f32,
    h2: f32,
    h3: f32,
    u: f32,
) -> (Vec2, f32) {
    let dt0 = (p1.dist_sq(p0) + (h1 - h0).powi(2)).powf(0.25).max(1e-4);
    let dt1 = (p2.dist_sq(p1) + (h2 - h1).powi(2)).powf(0.25).max(1e-4);
    let dt2 = (p3.dist_sq(p2) + (h3 - h2).powi(2)).powf(0.25).max(1e-4);

    let t0 = 0.0;
    let t1 = dt0;
    let t2 = t1 + dt1;
    let t3 = t2 + dt2;
    let t = t1 + u * (t2 - t1);

    let lerp_v = |a: Vec2, b: Vec2, ta: f32, tb: f32| -> Vec2 {
        let denom = (tb - ta).max(1e-5);
        a * ((tb - t) / denom) + b * ((t - ta) / denom)
    };
    let lerp_f = |a: f32, b: f32, ta: f32, tb: f32| -> f32 {
        let denom = (tb - ta).max(1e-5);
        a * ((tb - t) / denom) + b * ((t - ta) / denom)
    };

    let a1 = lerp_v(p0, p1, t0, t1);
    let a2 = lerp_v(p1, p2, t1, t2);
    let a3 = lerp_v(p2, p3, t2, t3);
    let b1 = lerp_v(a1, a2, t0, t2);
    let b2 = lerp_v(a2, a3, t1, t3);
    let c = lerp_v(b1, b2, t1, t2);

    let ha1 = lerp_f(h0, h1, t0, t1);
    let ha2 = lerp_f(h1, h2, t1, t2);
    let ha3 = lerp_f(h2, h3, t2, t3);
    let hb1 = lerp_f(ha1, ha2, t0, t2);
    let hb2 = lerp_f(ha2, ha3, t1, t3);
    let hc = lerp_f(hb1, hb2, t1, t2);

    (c, hc)
}
