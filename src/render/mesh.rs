use crate::physics::{PathStyle, TransitPath};
use crate::tables::geom3::{cabinet_wall_top, upper_z_for_table, UPPER_DECK_THICK};
use crate::tables::InsertShape;
use glam::{Mat4, Quat, Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 2],
}

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_v(&mut self, pos: Vec3, normal: Vec3, tangent: Vec3, uv: [f32; 2]) -> u32 {
        let idx = self.vertices.len() as u32;
        self.vertices.push(Vertex {
            pos: pos.to_array(),
            normal: normal.normalize_or_zero().to_array(),
            tangent: [tangent.x, tangent.y, tangent.z, 1.0],
            uv,
        });
        idx
    }

    pub fn push_tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.push(a);
        self.indices.push(b);
        self.indices.push(c);
    }

    pub fn push_quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }

    pub fn append_transformed(&mut self, other: &MeshData, xform: Mat4) {
        let base = self.vertices.len() as u32;
        let nm = xform.inverse().transpose();
        for v in &other.vertices {
            let p = xform.transform_point3(Vec3::from_array(v.pos));
            let n = nm.transform_vector3(Vec3::from_array(v.normal)).normalize_or_zero();
            let t = xform.transform_vector3(Vec3::new(v.tangent[0], v.tangent[1], v.tangent[2])).normalize_or_zero();
            self.vertices.push(Vertex {
                pos: p.to_array(),
                normal: n.to_array(),
                tangent: [t.x, t.y, t.z, v.tangent[3]],
                uv: v.uv,
            });
        }
        for &i in &other.indices {
            self.indices.push(base + i);
        }
    }

    pub fn compute_flat_normals(&mut self) {
        let mut new_v = Vec::with_capacity(self.indices.len());
        let mut new_i = Vec::with_capacity(self.indices.len());
        for tri in self.indices.as_chunks::<3>().0 {
            let a = self.vertices[tri[0] as usize];
            let b = self.vertices[tri[1] as usize];
            let c = self.vertices[tri[2] as usize];
            let pa = Vec3::from_array(a.pos);
            let pb = Vec3::from_array(b.pos);
            let pc = Vec3::from_array(c.pos);
            let n = (pb - pa).cross(pc - pa).normalize_or_zero();
            let t = (pb - pa).normalize_or_zero();
            for mut v in [a, b, c] {
                v.normal = n.to_array();
                v.tangent = [t.x, t.y, t.z, 1.0];
                new_i.push(new_v.len() as u32);
                new_v.push(v);
            }
        }
        self.vertices = new_v;
        self.indices = new_i;
    }

    pub fn append_box(&mut self, center: Vec3, half: Vec3, uv_scale: [f32; 2]) {
        let faces: [(Vec3, Vec3, Vec3); 6] = [
            (Vec3::Z, Vec3::X, Vec3::Y),
            (-Vec3::Z, -Vec3::X, Vec3::Y),
            (Vec3::X, Vec3::Y, Vec3::Z),
            (-Vec3::X, -Vec3::Y, Vec3::Z),
            (Vec3::Y, -Vec3::X, Vec3::Z),
            (-Vec3::Y, Vec3::X, Vec3::Z),
        ];
        for (n, u, v) in faces {
            let fc = center + n * (n.abs() * half);
            let hu = u * (u.abs() * half).length();
            let hv = v * (v.abs() * half).length();
            let i0 = self.push_v(fc - hu - hv, n, u, [0.0, 0.0]);
            let i1 = self.push_v(fc + hu - hv, n, u, [uv_scale[0], 0.0]);
            let i2 = self.push_v(fc + hu + hv, n, u, [uv_scale[0], uv_scale[1]]);
            let i3 = self.push_v(fc - hu + hv, n, u, [0.0, uv_scale[1]]);
            self.push_quad(i0, i1, i2, i3);
        }
    }

    pub fn append_lathe(&mut self, profile: &[(f32, f32)], segs: usize, z_offset: f32) {
        let rings = profile.len();
        if rings < 2 {
            return;
        }
        let base = self.vertices.len() as u32;
        for (ri, &(r, z)) in profile.iter().enumerate() {
            let v = ri as f32 / (rings - 1) as f32;
            let prev = profile[ri.saturating_sub(1)];
            let next = profile[(ri + 1).min(rings - 1)];
            let dr = next.0 - prev.0;
            let dz = next.1 - prev.1;
            // Outward normal perpendicular to (dr, dz) in (r, z) plane
            let nr_raw = dz;
            let nz_raw = -dr;
            let nl = (nr_raw * nr_raw + nz_raw * nz_raw).sqrt().max(1e-6);
            let nr = nr_raw / nl;
            let nz = nz_raw / nl;

            for si in 0..=segs {
                let u = si as f32 / segs as f32;
                let ang = u * core::f32::consts::TAU;
                let (sa, ca) = ang.sin_cos();
                let pos = Vec3::new(r * ca, r * sa, z + z_offset);
                let n = Vec3::new(nr * ca, nr * sa, nz);
                let t = Vec3::new(-sa, ca, 0.0);
                self.push_v(pos, n, t, [u, v]);
            }
        }
        let stride = (segs + 1) as u32;
        for ri in 0..(rings - 1) as u32 {
            for si in 0..segs as u32 {
                let a = base + ri * stride + si;
                let b = a + 1;
                let c = a + stride + 1;
                let d = a + stride;
                self.push_quad(a, b, c, d);
            }
        }
    }

    pub fn append_tube(&mut self, pts: &[Vec3], radius: f32, sides: usize) {
        if pts.len() < 2 {
            return;
        }
        let base = self.vertices.len() as u32;
        let mut prev_n = Vec3::Z;
        for (i, &p) in pts.iter().enumerate() {
            let p0 = pts[i.saturating_sub(1)];
            let p1 = pts[(i + 1).min(pts.len() - 1)];
            let tang = (p1 - p0).normalize_or_zero();
            let mut n = (prev_n - tang * prev_n.dot(tang)).normalize_or_zero();
            if n.length_squared() < 0.01 {
                let up = if tang.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
                n = up.cross(tang).normalize_or_zero();
            }
            prev_n = n;
            let b = tang.cross(n).normalize_or_zero();
            let u = i as f32 / (pts.len() - 1).max(1) as f32;
            for si in 0..=sides {
                let v = si as f32 / sides as f32;
                let ang = v * core::f32::consts::TAU;
                let (sa, ca) = ang.sin_cos();
                let radial = n * ca + b * sa;
                self.push_v(p + radial * radius, radial, tang, [u * 4.0, v]);
            }
        }
        let stride = (sides + 1) as u32;
        for i in 0..(pts.len() - 1) as u32 {
            for si in 0..sides as u32 {
                let a = base + i * stride + si;
                let b = a + 1;
                let c = a + stride + 1;
                let d = a + stride;
                self.push_quad(a, d, c, b);
            }
        }
    }

    pub fn append_torus(&mut self, major_r: f32, minor_r: f32, maj_segs: usize, min_segs: usize) {
        let base = self.vertices.len() as u32;
        for i in 0..=maj_segs {
            let u = i as f32 / maj_segs as f32;
            let a = u * core::f32::consts::TAU;
            let (sa, ca) = a.sin_cos();
            let radial = Vec3::new(ca, sa, 0.0);
            let tang = Vec3::new(-sa, ca, 0.0);
            for j in 0..=min_segs {
                let v = j as f32 / min_segs as f32;
                let b = v * core::f32::consts::TAU;
                let (sb, cb) = b.sin_cos();
                let n = radial * cb + Vec3::Z * sb;
                let p = radial * major_r + n * minor_r;
                self.push_v(p, n, tang, [u * 4.0, v]);
            }
        }
        let stride = (min_segs + 1) as u32;
        for i in 0..maj_segs as u32 {
            for j in 0..min_segs as u32 {
                let a = base + i * stride + j;
                let b = a + 1;
                let c = a + stride + 1;
                let d = a + stride;
                self.push_quad(a, d, c, b);
            }
        }
    }
}

/// Lower deck planar mesh covering X in [0,1], Y in [0,2], Z = 0.
/// UV maps (nx, ny) = (X, 1 - Y/2) so top of texture (v=0) is back wall (Y=2, ny=0).
pub fn lower_playfield_mesh() -> MeshData {
    let mut m = MeshData::new();
    let i0 = m.push_v(Vec3::new(0.0, 0.0, 0.0), Vec3::Z, Vec3::X, [0.0, 1.0]);
    let i1 = m.push_v(Vec3::new(1.0, 0.0, 0.0), Vec3::Z, Vec3::X, [1.0, 1.0]);
    let i2 = m.push_v(Vec3::new(1.0, 2.0, 0.0), Vec3::Z, Vec3::X, [1.0, 0.0]);
    let i3 = m.push_v(Vec3::new(0.0, 2.0, 0.0), Vec3::Z, Vec3::X, [0.0, 0.0]);
    m.push_quad(i0, i1, i2, i3);
    m
}

/// Cabinet glass sheen overlay (sits slightly below top rim).
pub fn cabinet_glass_mesh() -> MeshData {
    let mut m = MeshData::new();
    let x0 = 0.0;
    let x1 = 1.0;
    let y0 = 0.0;
    let y1 = 2.0;
    let z0 = cabinet_wall_top(y0) - 0.008;
    let z1 = cabinet_wall_top(y1) - 0.008;
    let n = Vec3::new(0.0, -(z1 - z0) / (y1 - y0), 1.0).normalize();
    let i0 = m.push_v(Vec3::new(x0, y0, z0), n, Vec3::X, [0.0, 1.0]);
    let i1 = m.push_v(Vec3::new(x1, y0, z0), n, Vec3::X, [1.0, 1.0]);
    let i2 = m.push_v(Vec3::new(x1, y1, z1), n, Vec3::X, [1.0, 0.0]);
    let i3 = m.push_v(Vec3::new(x0, y1, z1), n, Vec3::X, [0.0, 0.0]);
    m.push_quad(i0, i1, i2, i3);
    m
}

/// Convert normalized `(nx, ny)` polygon into CCW table-space XY points.
fn poly_to_table_ccw(poly: &[(f32, f32)]) -> Vec<Vec2> {
    let mut pts: Vec<Vec2> = poly.iter().map(|&(nx, ny)| Vec2::new(nx, 2.0 * (1.0 - ny))).collect();
    let n = pts.len();
    if n < 3 {
        return pts;
    }
    let mut area2 = 0.0f32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        area2 += a.x * b.y - b.x * a.y;
    }
    if area2 < 0.0 {
        pts.reverse();
    }
    pts
}

fn ear_clip(pts: &[Vec2]) -> Vec<[usize; 3]> {
    let mut tris = Vec::new();
    let mut idx: Vec<usize> = (0..pts.len()).collect();
    let cross2 = |a: Vec2, b: Vec2, c: Vec2| -> f32 {
        (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
    };
    let in_tri = |p: Vec2, a: Vec2, b: Vec2, c: Vec2| -> bool {
        let c1 = cross2(a, b, p);
        let c2 = cross2(b, c, p);
        let c3 = cross2(c, a, p);
        c1 >= -1e-6 && c2 >= -1e-6 && c3 >= -1e-6
    };
    let mut guard = 0usize;
    while idx.len() > 3 && guard < 256 {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for i in 0..m {
            let i0 = idx[(i + m - 1) % m];
            let i1 = idx[i];
            let i2 = idx[(i + 1) % m];
            if cross2(pts[i0], pts[i1], pts[i2]) <= 1e-6 {
                continue;
            }
            let any_inside = idx.iter().any(|&k| k != i0 && k != i1 && k != i2 && in_tri(pts[k], pts[i0], pts[i1], pts[i2]));
            if !any_inside {
                tris.push([i0, i1, i2]);
                idx.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

/// Custom-shaped beveled clear-acrylic upper mini-deck mesh (§3.2):
/// thickness `UPPER_DECK_THICK` (0.012 W), 45-degree bevel `0.004 W`.
pub fn mini_deck_plate_mesh(footprint: &[(f32, f32)], extra_pitch_deg: f32) -> MeshData {
    let mut m = MeshData::new();
    let pts = poly_to_table_ccw(footprint);
    let n = pts.len();
    if n < 3 {
        return m;
    }
    let z_top = upper_z_for_table(extra_pitch_deg, 0.25);
    let z_bot = z_top - UPPER_DECK_THICK;
    let bev = 0.004f32;

    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in &pts {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let span_x = (max_x - min_x).max(0.05);
    let span_y = (max_y - min_y).max(0.05);
    let uv_of = |p: Vec2| -> [f32; 2] {
        [(p.x - min_x) / span_x, 1.0 - (p.y - min_y) / span_y]
    };

    // Inset top ring for crisp 45-degree chamfer bevel
    let top_pts: Vec<Vec2> = (0..n)
        .map(|i| {
            let pp = pts[(i + n - 1) % n];
            let pc = pts[i];
            let pn = pts[(i + 1) % n];
            let e0 = (pc - pp).normalize_or_zero();
            let e1 = (pn - pc).normalize_or_zero();
            let n0 = Vec2::new(-e0.y, e0.x);
            let n1 = Vec2::new(-e1.y, e1.x);
            let bis = (n0 + n1).normalize_or_zero();
            let denom = bis.dot(n0).max(0.35);
            pc + bis * (bev / denom).min(0.014)
        })
        .collect();

    let tris = ear_clip(&top_pts);
    let top_start = m.vertices.len() as u32;
    for &p in &top_pts {
        m.push_v(Vec3::new(p.x, p.y, z_top), Vec3::Z, Vec3::X, uv_of(p));
    }
    let bot_start = m.vertices.len() as u32;
    for &p in &pts {
        m.push_v(Vec3::new(p.x, p.y, z_bot), -Vec3::Z, Vec3::X, uv_of(p));
    }
    for [a, b, c] in &tris {
        m.push_tri(top_start + *a as u32, top_start + *b as u32, top_start + *c as u32);
        m.push_tri(bot_start + *c as u32, bot_start + *b as u32, bot_start + *a as u32);
    }

    // 45-degree top bevel + vertical side skirt
    for i in 0..n {
        let j = (i + 1) % n;
        let o0 = pts[i];
        let o1 = pts[j];
        let t0 = top_pts[i];
        let t1 = top_pts[j];
        let ed = (o1 - o0).normalize_or_zero();
        let out_n = Vec3::new(ed.y, -ed.x, 0.0).normalize_or_zero();
        let bev_n = (out_n + Vec3::Z).normalize_or_zero();

        let a = m.push_v(Vec3::new(t0.x, t0.y, z_top), bev_n, Vec3::new(ed.x, ed.y, 0.0), [0.0, 0.0]);
        let b = m.push_v(Vec3::new(t1.x, t1.y, z_top), bev_n, Vec3::new(ed.x, ed.y, 0.0), [1.0, 0.0]);
        let c = m.push_v(Vec3::new(o1.x, o1.y, z_top - bev), bev_n, Vec3::new(ed.x, ed.y, 0.0), [1.0, 0.5]);
        let d = m.push_v(Vec3::new(o0.x, o0.y, z_top - bev), bev_n, Vec3::new(ed.x, ed.y, 0.0), [0.0, 0.5]);
        m.push_quad(a, d, c, b);

        let a = m.push_v(Vec3::new(o0.x, o0.y, z_top - bev), out_n, Vec3::new(ed.x, ed.y, 0.0), [0.0, 0.5]);
        let b = m.push_v(Vec3::new(o1.x, o1.y, z_top - bev), out_n, Vec3::new(ed.x, ed.y, 0.0), [1.0, 0.5]);
        let c = m.push_v(Vec3::new(o1.x, o1.y, z_bot), out_n, Vec3::new(ed.x, ed.y, 0.0), [1.0, 1.0]);
        let d = m.push_v(Vec3::new(o0.x, o0.y, z_bot), out_n, Vec3::new(ed.x, ed.y, 0.0), [0.0, 1.0]);
        m.push_quad(a, d, c, b);
    }
    m
}

/// Edge-lit LED rail hugging the custom mini-deck perimeter (§3.2).
pub fn mini_deck_led_rail_mesh(footprint: &[(f32, f32)], extra_pitch_deg: f32) -> MeshData {
    let mut m = MeshData::new();
    let pts2 = poly_to_table_ccw(footprint);
    if pts2.len() < 3 {
        return m;
    }
    let z = upper_z_for_table(extra_pitch_deg, 0.25) - UPPER_DECK_THICK * 0.55;
    let mut pts: Vec<Vec3> = pts2.iter().map(|p| Vec3::new(p.x, p.y, z)).collect();
    pts.push(pts[0]);
    m.append_tube(&pts, 0.0052, 8);
    m
}

/// Sculpted 6-sided hex chrome/brass post for mini-deck vertices (§3.2).
pub fn hex_post_mesh(height: f32) -> MeshData {
    let mut m = MeshData::new();
    let h = height.max(0.06);
    let profile = [
        (0.017, 0.0),
        (0.017, 0.012),
        (0.012, 0.018),
        (0.011, h - 0.018),
        (0.016, h - 0.010),
        (0.016, h),
    ];
    m.append_lathe(&profile, 6, 0.0);
    m
}

/// Translucent beveled plastic cover strips over orbit guides & chute walls + mounting screws!
pub fn build_plastic_trim_mesh(table: &crate::tables::TableDef) -> MeshData {
    let mut m = MeshData::new();
    for chute in &table.chutes {
        let lw = Vec3::new(chute.l.0, 2.0 * (1.0 - chute.l.1), 0.046);
        let rw = Vec3::new(chute.r.0, 2.0 * (1.0 - chute.r.1), 0.046);
        let ed = (rw - lw).normalize_or_zero();
        let mut n_in = Vec3::new(-ed.y, ed.x, 0.0);
        if n_in.y < 0.0 {
            n_in = -n_in;
        }
        let d = chute.depth_ny * 2.0;
        let p0 = lw;
        let p1 = rw;
        let p2 = rw + n_in * d;
        let p3 = lw + n_in * d;
        let a = m.push_v(p0, Vec3::Z, ed, [0.0, 0.0]);
        let b = m.push_v(p1, Vec3::Z, ed, [1.0, 0.0]);
        let c = m.push_v(p2, Vec3::Z, ed, [1.0, 1.0]);
        let dd = m.push_v(p3, Vec3::Z, ed, [0.0, 1.0]);
        m.push_quad(a, b, c, dd);
    }
    // Orbit arch trim plates (left & right lower plastic shoulders)
    let l_plate = [
        Vec2::new(0.025, 2.0 - 0.80),
        Vec2::new(0.105, 2.0 - 0.80),
        Vec2::new(0.105, 2.0 - 0.96),
        Vec2::new(0.025, 2.0 - 0.96),
    ];
    let r_plate = [
        Vec2::new(0.795, 2.0 - 0.80),
        Vec2::new(0.880, 2.0 - 0.80),
        Vec2::new(0.880, 2.0 - 0.92),
        Vec2::new(0.795, 2.0 - 0.92),
    ];
    for plate in [l_plate, r_plate] {
        let z = 0.046;
        let a = m.push_v(Vec3::new(plate[0].x, plate[0].y, z), Vec3::Z, Vec3::X, [0.0, 0.0]);
        let b = m.push_v(Vec3::new(plate[1].x, plate[1].y, z), Vec3::Z, Vec3::X, [1.0, 0.0]);
        let c = m.push_v(Vec3::new(plate[2].x, plate[2].y, z), Vec3::Z, Vec3::X, [1.0, 1.0]);
        let d = m.push_v(Vec3::new(plate[3].x, plate[3].y, z), Vec3::Z, Vec3::X, [0.0, 1.0]);
        m.push_quad(a, b, c, d);
    }
    m
}

/// Chrome mounting screws sitting atop slingshot covers, chute plastics, and orbit plastics (2 each).
pub fn build_screws_mesh(table: &crate::tables::TableDef) -> MeshData {
    let mut m = MeshData::new();
    let mut add_screw = |x: f32, yt: f32, z: f32| {
        let mut s = MeshData::new();
        s.append_lathe(&[(0.0, z + 0.0045), (0.0052, z + 0.003), (0.0055, z)], 8, 0.0);
        m.append_transformed(&s, Mat4::from_translation(Vec3::new(x, yt, 0.0)));
    };
    // 2 screws per slingshot plastic cover
    add_screw(0.212, 2.0 - 1.48, 0.042);
    add_screw(0.246, 2.0 - 1.62, 0.042);
    add_screw(0.688, 2.0 - 1.48, 0.042);
    add_screw(0.654, 2.0 - 1.62, 0.042);
    // 2 screws per chute plastic cover
    for chute in &table.chutes {
        add_screw(chute.l.0 + 0.012, 2.0 * (1.0 - chute.l.1) + 0.015, 0.046);
        add_screw(chute.r.0 - 0.012, 2.0 * (1.0 - chute.r.1) + 0.015, 0.046);
    }
    // 2 screws on orbit plastic shoulders
    add_screw(0.042, 2.0 - 0.84, 0.046);
    add_screw(0.088, 2.0 - 0.92, 0.046);
    add_screw(0.812, 2.0 - 0.82, 0.046);
    add_screw(0.862, 2.0 - 0.90, 0.046);
    m
}

/// Thin metallic spinner blade suspended on an axle above the spinner lane.
pub fn spinner_blade_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.append_box(Vec3::ZERO, Vec3::new(0.026, 0.0025, 0.018), [1.0, 1.0]);
    m
}

/// Dark drop-target slot bezel flush on the playfield surface.
pub fn drop_slot_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.append_box(Vec3::new(0.0, 0.0, 0.001), Vec3::new(0.026, 0.0085, 0.0012), [1.0, 1.0]);
    m
}

/// Soft dark contact shadow quad lying directly beneath a pinball ball on its deck.
pub fn ball_shadow_quad(radius: f32) -> MeshData {
    let mut m = MeshData::new();
    let r = radius;
    let i0 = m.push_v(Vec3::new(-r, -r, 0.0), Vec3::Z, Vec3::X, [0.0, 1.0]);
    let i1 = m.push_v(Vec3::new(r, -r, 0.0), Vec3::Z, Vec3::X, [1.0, 1.0]);
    let i2 = m.push_v(Vec3::new(r, r, 0.0), Vec3::Z, Vec3::X, [1.0, 0.0]);
    let i3 = m.push_v(Vec3::new(-r, r, 0.0), Vec3::Z, Vec3::X, [0.0, 0.0]);
    m.push_quad(i0, i1, i2, i3);
    m
}
pub fn cabinet_body_mesh() -> MeshData {
    let mut m = MeshData::new();
    let wall_t = 0.055;

    // Under-playfield solid cabinet box (strictly below Z = 0 so it never Z-fights with the playfield!)
    m.append_box(Vec3::new(0.50, 0.97, -0.070), Vec3::new(0.56, 1.09, 0.045), [2.0, 3.0]);

    // Left and right tapered sightline side walls (2 segments: front sloped 0..0.90, back flat 0.90..2.02)
    for is_right in [false, true] {
        let x_in = if is_right { 1.0 } else { 0.0 };
        let x_out = if is_right { 1.0 + wall_t } else { -wall_t };
        let pts_y = [0.0f32, 0.90, 2.04];
        for seg in 0..2 {
            let y0 = pts_y[seg];
            let y1 = pts_y[seg + 1];
            let z0 = cabinet_wall_top(y0);
            let z1 = cabinet_wall_top(y1);
            let zb = -0.09;

            // Inner wall face
            let n_in = if is_right { -Vec3::X } else { Vec3::X };
            let i0 = m.push_v(Vec3::new(x_in, y0, zb), n_in, Vec3::Y, [y0, 0.0]);
            let i1 = m.push_v(Vec3::new(x_in, y1, zb), n_in, Vec3::Y, [y1, 0.0]);
            let i2 = m.push_v(Vec3::new(x_in, y1, z1), n_in, Vec3::Y, [y1, z1]);
            let i3 = m.push_v(Vec3::new(x_in, y0, z0), n_in, Vec3::Y, [y0, z0]);
            if is_right { m.push_quad(i0, i3, i2, i1); } else { m.push_quad(i0, i1, i2, i3); }

            // Outer wall face
            let n_out = -n_in;
            let o0 = m.push_v(Vec3::new(x_out, y0, zb), n_out, Vec3::Y, [y0, 0.0]);
            let o1 = m.push_v(Vec3::new(x_out, y1, zb), n_out, Vec3::Y, [y1, 0.0]);
            let o2 = m.push_v(Vec3::new(x_out, y1, z1), n_out, Vec3::Y, [y1, z1]);
            let o3 = m.push_v(Vec3::new(x_out, y0, z0), n_out, Vec3::Y, [y0, z0]);
            if is_right { m.push_quad(o0, o1, o2, o3); } else { m.push_quad(o0, o3, o2, o1); }

            // Top flat cap under siderail
            let n_top = Vec3::new(0.0, -(z1 - z0) / (y1 - y0), 1.0).normalize();
            let t0 = m.push_v(Vec3::new(x_in.min(x_out), y0, z0), n_top, Vec3::X, [0.0, y0]);
            let t1 = m.push_v(Vec3::new(x_in.max(x_out), y0, z0), n_top, Vec3::X, [1.0, y0]);
            let t2 = m.push_v(Vec3::new(x_in.max(x_out), y1, z1), n_top, Vec3::X, [1.0, y1]);
            let t3 = m.push_v(Vec3::new(x_in.min(x_out), y1, z1), n_top, Vec3::X, [0.0, y1]);
            m.push_quad(t0, t1, t2, t3);
        }
    }

    // Back wall
    m.append_box(Vec3::new(0.50, 2.04, 0.175), Vec3::new(0.555, 0.04, 0.265), [2.0, 1.0]);
    // Recessed plunger lane divider inner rail
    m.append_box(Vec3::new(0.885, 0.90, 0.032), Vec3::new(0.008, 0.85, 0.032), [0.2, 3.0]);
    // Dark bottom inner apron skirt around drain (strictly behind drain Z = -0.005..+0.015)
    m.append_box(Vec3::new(0.45, 0.02, 0.012), Vec3::new(0.43, 0.032, 0.012), [1.0, 0.3]);

    m
}

/// Beveled chrome/brass siderails + wide front lockbar + sculpted apron concealing drain.
pub fn cabinet_rails_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Wide beveled front lockbar
    m.append_box(Vec3::new(0.50, -0.055, 0.055), Vec3::new(0.568, 0.058, 0.048), [2.0, 0.5]);
    // Chamfered top lip of lockbar
    m.append_box(Vec3::new(0.50, -0.045, 0.105), Vec3::new(0.562, 0.048, 0.012), [2.0, 0.4]);

    // Left and right sloped beveled siderail trims
    for is_right in [false, true] {
        let xc = if is_right { 1.028 } else { -0.028 };
        let pts = [
            Vec3::new(xc, -0.02, cabinet_wall_top(0.0) + 0.010),
            Vec3::new(xc, 0.90, cabinet_wall_top(0.90) + 0.010),
            Vec3::new(xc, 2.04, cabinet_wall_top(2.04) + 0.010),
        ];
        m.append_tube(&pts, 0.024, 6);
        // Inner decorative top corner trim cap
        m.append_box(Vec3::new(xc, 2.04, cabinet_wall_top(2.04) + 0.008), Vec3::new(0.032, 0.045, 0.022), [0.5, 0.5]);
    }
    // Back rail cap bar
    m.append_box(Vec3::new(0.50, 2.04, cabinet_wall_top(2.04) + 0.010), Vec3::new(0.565, 0.032, 0.022), [2.0, 0.4]);
    // Apron metallic arch wings framing drain (low profile so flippers remain 100% visible)
    m.append_box(Vec3::new(0.145, 0.035, 0.028), Vec3::new(0.135, 0.045, 0.016), [0.8, 0.3]);
    m.append_box(Vec3::new(0.755, 0.035, 0.028), Vec3::new(0.135, 0.045, 0.016), [0.8, 0.3]);

    m
}

/// Turned lathe chrome/brass pillar supporting the Upper Deck plate.
pub fn pillar_mesh(height: f32) -> MeshData {
    let mut m = MeshData::new();
    let h = height.max(0.06);
    let profile = [
        (0.022, 0.0),
        (0.022, 0.010),
        (0.016, 0.016),
        (0.011, 0.022),
        (0.010, h * 0.28),
        (0.014, h * 0.32),
        (0.010, h * 0.36),
        (0.010, h * 0.64),
        (0.014, h * 0.68),
        (0.010, h * 0.72),
        (0.011, h - 0.020),
        (0.018, h - 0.010),
        (0.018, h),
    ];
    m.append_lathe(&profile, 16, 0.0);
    m
}

/// Tapered flipper bat mesh with pivot at origin, extending along +X.
pub fn flipper_mesh(len: f32, r_base: f32, r_tip: f32, height: f32) -> MeshData {
    let mut m = MeshData::new();
    let mut ring: Vec<(f32, f32)> = Vec::new();
    let arc_segs = 10;
    // Tip semicircle around (len, 0)
    for i in 0..=arc_segs {
        let a = -core::f32::consts::FRAC_PI_2 + i as f32 / arc_segs as f32 * core::f32::consts::PI;
        ring.push((len + r_tip * a.cos(), r_tip * a.sin()));
    }
    // Base semicircle around (0, 0)
    for i in 0..=arc_segs {
        let a = core::f32::consts::FRAC_PI_2 + i as f32 / arc_segs as f32 * core::f32::consts::PI;
        ring.push((r_base * a.cos(), r_base * a.sin()));
    }
    let top_c = m.push_v(Vec3::new(len * 0.4, 0.0, height), Vec3::Z, Vec3::X, [0.5, 0.5]);
    let bot_c = m.push_v(Vec3::new(len * 0.4, 0.0, 0.0), -Vec3::Z, Vec3::X, [0.5, 0.5]);
    let n = ring.len();
    let t_start = m.vertices.len() as u32;
    for &(px, py) in &ring {
        m.push_v(Vec3::new(px, py, height), Vec3::Z, Vec3::X, [px / len, py / r_base * 0.5 + 0.5]);
    }
    let b_start = m.vertices.len() as u32;
    for &(px, py) in &ring {
        m.push_v(Vec3::new(px, py, 0.0), -Vec3::Z, Vec3::X, [px / len, py / r_base * 0.5 + 0.5]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        m.push_tri(top_c, t_start + i as u32, t_start + j as u32);
        m.push_tri(bot_c, b_start + j as u32, b_start + i as u32);
        let p0 = ring[i];
        let p1 = ring[j];
        let ed = Vec2::new(p1.0 - p0.0, p1.1 - p0.1).normalize_or_zero();
        let on = Vec3::new(ed.y, -ed.x, 0.0);
        let a = m.push_v(Vec3::new(p0.0, p0.1, height), on, Vec3::new(ed.x, ed.y, 0.0), [0.0, 0.0]);
        let b = m.push_v(Vec3::new(p1.0, p1.1, height), on, Vec3::new(ed.x, ed.y, 0.0), [1.0, 0.0]);
        let c = m.push_v(Vec3::new(p1.0, p1.1, 0.0), on, Vec3::new(ed.x, ed.y, 0.0), [1.0, 1.0]);
        let d = m.push_v(Vec3::new(p0.0, p0.1, 0.0), on, Vec3::new(ed.x, ed.y, 0.0), [0.0, 1.0]);
        m.push_quad(a, d, c, b);
    }
    // Raised chrome pivot cap
    let cap_prof = [(0.0, height + 0.008), (r_base * 0.62, height + 0.005), (r_base * 0.72, height)];
    m.append_lathe(&cap_prof, 14, 0.0);
    m
}

/// Thick sculpted rubber band wrap hugging the entire perimeter of a flipper bat.
pub fn flipper_rubber_mesh(len: f32, r_base: f32, r_tip: f32, height: f32) -> MeshData {
    let mut m = MeshData::new();
    let mut ring: Vec<(f32, f32)> = Vec::new();
    let arc_segs = 10;
    let rb = r_base + 0.0042;
    let rt = r_tip + 0.0038;
    for i in 0..=arc_segs {
        let a = -core::f32::consts::FRAC_PI_2 + i as f32 / arc_segs as f32 * core::f32::consts::PI;
        ring.push((len + rt * a.cos(), rt * a.sin()));
    }
    for i in 0..=arc_segs {
        let a = core::f32::consts::FRAC_PI_2 + i as f32 / arc_segs as f32 * core::f32::consts::PI;
        ring.push((rb * a.cos(), rb * a.sin()));
    }
    let inner_rb = (r_base - 0.0018).max(0.002);
    let inner_rt = (r_tip - 0.0018).max(0.002);
    let mut inner: Vec<(f32, f32)> = Vec::new();
    for i in 0..=arc_segs {
        let a = -core::f32::consts::FRAC_PI_2 + i as f32 / arc_segs as f32 * core::f32::consts::PI;
        inner.push((len + inner_rt * a.cos(), inner_rt * a.sin()));
    }
    for i in 0..=arc_segs {
        let a = core::f32::consts::FRAC_PI_2 + i as f32 / arc_segs as f32 * core::f32::consts::PI;
        inner.push((inner_rb * a.cos(), inner_rb * a.sin()));
    }
    let z0 = 0.002;
    let z1 = height + 0.002;
    let n = ring.len();
    for i in 0..n {
        let j = (i + 1) % n;
        let p0 = ring[i];
        let p1 = ring[j];
        let q0 = inner[i];
        let q1 = inner[j];
        let ed = Vec2::new(p1.0 - p0.0, p1.1 - p0.1).normalize_or_zero();
        let on = Vec3::new(ed.y, -ed.x, 0.0);
        // Outer rubber wall
        let a = m.push_v(Vec3::new(p0.0, p0.1, z1), on, Vec3::new(ed.x, ed.y, 0.0), [0.0, 0.0]);
        let b = m.push_v(Vec3::new(p1.0, p1.1, z1), on, Vec3::new(ed.x, ed.y, 0.0), [1.0, 0.0]);
        let c = m.push_v(Vec3::new(p1.0, p1.1, z0), on, Vec3::new(ed.x, ed.y, 0.0), [1.0, 1.0]);
        let d = m.push_v(Vec3::new(p0.0, p0.1, z0), on, Vec3::new(ed.x, ed.y, 0.0), [0.0, 1.0]);
        m.push_quad(a, d, c, b);
        // Bold top rubber lip rim (visible straight down from phone camera!)
        let ta = m.push_v(Vec3::new(q0.0, q0.1, z1), Vec3::Z, Vec3::X, [0.0, 0.0]);
        let tb = m.push_v(Vec3::new(q1.0, q1.1, z1), Vec3::Z, Vec3::X, [1.0, 0.0]);
        let tc = m.push_v(Vec3::new(p1.0, p1.1, z1), Vec3::Z, Vec3::X, [1.0, 1.0]);
        let td = m.push_v(Vec3::new(p0.0, p0.1, z1), Vec3::Z, Vec3::X, [0.0, 1.0]);
        m.push_quad(ta, tb, tc, td);
    }
    m
}

/// Extruded 3D triangular slingshot cover.
pub fn slingshot_mesh(a: Vec2, b: Vec2, c: Vec2, z0: f32, z1: f32) -> MeshData {
    let mut m = MeshData::new();
    // Ensure CCW winding in XY
    let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    let pts = if cross >= 0.0 { [a, b, c] } else { [a, c, b] };
    let t0 = m.push_v(Vec3::new(pts[0].x, pts[0].y, z1), Vec3::Z, Vec3::X, [0.0, 0.0]);
    let t1 = m.push_v(Vec3::new(pts[1].x, pts[1].y, z1), Vec3::Z, Vec3::X, [1.0, 0.0]);
    let t2 = m.push_v(Vec3::new(pts[2].x, pts[2].y, z1), Vec3::Z, Vec3::X, [0.5, 1.0]);
    m.push_tri(t0, t1, t2);
    for i in 0..3 {
        let p0 = pts[i];
        let p1 = pts[(i + 1) % 3];
        let e = (p1 - p0).normalize_or_zero();
        let n = Vec3::new(e.y, -e.x, 0.0);
        let q0 = m.push_v(Vec3::new(p0.x, p0.y, z1), n, Vec3::new(e.x, e.y, 0.0), [0.0, 0.0]);
        let q1 = m.push_v(Vec3::new(p1.x, p1.y, z1), n, Vec3::new(e.x, e.y, 0.0), [1.0, 0.0]);
        let q2 = m.push_v(Vec3::new(p1.x, p1.y, z0), n, Vec3::new(e.x, e.y, 0.0), [1.0, 1.0]);
        let q3 = m.push_v(Vec3::new(p0.x, p0.y, z0), n, Vec3::new(e.x, e.y, 0.0), [0.0, 1.0]);
        m.push_quad(q0, q3, q2, q1);
    }
    m
}

/// UV sphere centered at origin (chrome steel pinball!).
pub fn uv_sphere(radius: f32, rings: usize, segs: usize) -> MeshData {
    let mut m = MeshData::new();
    for ri in 0..=rings {
        let v = ri as f32 / rings as f32;
        let phi = v * core::f32::consts::PI;
        let (sp, cp) = phi.sin_cos();
        for si in 0..=segs {
            let u = si as f32 / segs as f32;
            let theta = u * core::f32::consts::TAU;
            let (st, ct) = theta.sin_cos();
            let n = Vec3::new(sp * ct, sp * st, cp);
            let t = Vec3::new(-st, ct, 0.0);
            m.push_v(n * radius, n, t, [u, v]);
        }
    }
    let stride = (segs + 1) as u32;
    for ri in 0..rings as u32 {
        for si in 0..segs as u32 {
            let a = ri * stride + si;
            let b = a + 1;
            let c = a + stride + 1;
            let d = a + stride;
            m.push_quad(a, d, c, b);
        }
    }
    m
}

/// Extruded 3D coiled helical plunger spring (unit length 1.0 along +Y, scaled per plunger pull!).
pub fn helical_spring_mesh(radius: f32, wire_r: f32, turns: f32, segs: usize) -> MeshData {
    let mut m = MeshData::new();
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let ang = t * turns * core::f32::consts::TAU;
        pts.push(Vec3::new(ang.cos() * radius, t, ang.sin() * radius));
    }
    m.append_tube(&pts, wire_r, 6);
    m
}

/// Plunger shooter rod + rubber tip + outer knob.
pub fn plunger_rod_mesh() -> MeshData {
    let mut m = MeshData::new();
    let prof = [
        (0.0, 0.0),
        (0.016, 0.0),
        (0.016, 0.018),
        (0.008, 0.020),
        (0.008, 0.145),
        (0.022, 0.150),
        (0.024, 0.175),
        (0.016, 0.188),
        (0.0, 0.190),
    ];
    let mut lathe = MeshData::new();
    lathe.append_lathe(&prof, 14, 0.0);
    // Rotate so rod points along +Y from tip towards player (-Y)
    m.append_transformed(&lathe, Mat4::from_rotation_x(core::f32::consts::FRAC_PI_2));
    m
}

/// Raised metal guide wall segment along a physics segment converted to table space.
pub fn append_wall_seg(m: &mut MeshData, a: Vec3, b: Vec3, thick: f32, height: f32) {
    let d = b - a;
    let len = d.length();
    if len < 1e-4 {
        return;
    }
    let dir = d / len;
    let side = Vec3::new(-dir.y, dir.x, 0.0).normalize_or_zero() * thick;
    let h = Vec3::new(0.0, 0.0, height);
    let mid_uv = len * 2.0;

    let corners = [a - side, b - side, b + side, a + side];
    // Top face
    let t0 = m.push_v(corners[0] + h, Vec3::Z, dir, [0.0, 0.0]);
    let t1 = m.push_v(corners[1] + h, Vec3::Z, dir, [mid_uv, 0.0]);
    let t2 = m.push_v(corners[2] + h, Vec3::Z, dir, [mid_uv, 1.0]);
    let t3 = m.push_v(corners[3] + h, Vec3::Z, dir, [0.0, 1.0]);
    m.push_quad(t0, t1, t2, t3);

    // Side faces
    for i in 0..4 {
        let p0 = corners[i];
        let p1 = corners[(i + 1) % 4];
        let ed = (p1 - p0).normalize_or_zero();
        let n = Vec3::new(ed.y, -ed.x, 0.0);
        let q0 = m.push_v(p0 + h, n, ed, [0.0, 0.0]);
        let q1 = m.push_v(p1 + h, n, ed, [1.0, 0.0]);
        let q2 = m.push_v(p1, n, ed, [1.0, 1.0]);
        let q3 = m.push_v(p0, n, ed, [0.0, 1.0]);
        m.push_quad(q0, q3, q2, q1);
    }
}

/// Swept 3D ramp mesh (acrylic floor + side walls) OR multi-wire wireform with cross-ties!
pub fn path_mesh(tp: &TransitPath, rails_only: bool) -> MeshData {
    let mut m = MeshData::new();
    let samples = &tp.samples;
    if samples.len() < 2 {
        return m;
    }

    let to3 = |s: f32| -> Vec3 {
        let (p2, h) = tp.sample_3d_pos(s);
        Vec3::new(p2.x, 2.0 - p2.y, h)
    };

    match tp.style {
        PathStyle::AcrylicRamp => {
            let hw = 0.036;
            let wall_h = 0.036;
            let pts: Vec<Vec3> = samples.iter().map(|smp| to3(smp.s)).collect();
            if rails_only {
                // Gleaming chrome top rails along left and right wall rims
                let mut left_pts = Vec::with_capacity(pts.len());
                let mut right_pts = Vec::with_capacity(pts.len());
                for i in 0..pts.len() {
                    let tang = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
                    let side = tang.cross(Vec3::Z).normalize_or_zero();
                    left_pts.push(pts[i] - side * hw + Vec3::Z * wall_h);
                    right_pts.push(pts[i] + side * hw + Vec3::Z * wall_h);
                }
                m.append_tube(&left_pts, 0.004, 6);
                m.append_tube(&right_pts, 0.004, 6);
                // Vertical support struts every ~0.35 W where elevated
                let mut next_strut = 0.20f32;
                for smp in samples {
                    if smp.s >= next_strut && smp.height > 0.14 {
                        let p = Vec3::new(smp.pos.x, 2.0 - smp.pos.y, smp.height);
                        let base_z = if smp.height > 0.22 { 0.16 } else { 0.0 };
                        if p.z - base_z > 0.04 {
                            m.append_tube(&[Vec3::new(p.x, p.y, base_z), p], 0.0045, 6);
                        }
                        next_strut += 0.35;
                    }
                }
            } else {
                // Translucent U-profile acrylic channel
                for i in 0..(pts.len() - 1) {
                    let p0 = pts[i];
                    let p1 = pts[i + 1];
                    let tang = (p1 - p0).normalize_or_zero();
                    let side = tang.cross(Vec3::Z).normalize_or_zero();
                    let up = side.cross(tang).normalize_or_zero();
                    let u0 = i as f32 / (pts.len() - 1) as f32;
                    let u1 = (i + 1) as f32 / (pts.len() - 1) as f32;

                    let l0 = p0 - side * hw;
                    let r0 = p0 + side * hw;
                    let l1 = p1 - side * hw;
                    let r1 = p1 + side * hw;

                    // Floor
                    let a = m.push_v(l0, up, tang, [0.0, u0]);
                    let b = m.push_v(r0, up, tang, [1.0, u0]);
                    let c = m.push_v(r1, up, tang, [1.0, u1]);
                    let d = m.push_v(l1, up, tang, [0.0, u1]);
                    m.push_quad(a, b, c, d);

                    // Left wall
                    let wl = Vec3::Z * wall_h;
                    let a = m.push_v(l0, -side, tang, [0.0, u0]);
                    let b = m.push_v(l1, -side, tang, [0.0, u1]);
                    let c = m.push_v(l1 + wl, -side, tang, [1.0, u1]);
                    let d = m.push_v(l0 + wl, -side, tang, [1.0, u0]);
                    m.push_quad(a, d, c, b);

                    // Right wall
                    let a = m.push_v(r0, side, tang, [0.0, u0]);
                    let b = m.push_v(r1, side, tang, [0.0, u1]);
                    let c = m.push_v(r1 + wl, side, tang, [1.0, u1]);
                    let d = m.push_v(r0 + wl, side, tang, [1.0, u0]);
                    m.push_quad(a, b, c, d);
                }
            }
        }
        PathStyle::Wireform { wires } => {
            if !rails_only {
                return m;
            }
            let nw = wires.max(2) as usize;
            let pts: Vec<Vec3> = samples.iter().map(|smp| to3(smp.s)).collect();
            let mut offsets = Vec::new();
            match nw {
                2 => offsets.extend_from_slice(&[(-0.020, 0.008), (0.020, 0.008)]),
                3 => offsets.extend_from_slice(&[(-0.022, 0.008), (0.0, -0.002), (0.022, 0.008)]),
                _ => offsets.extend_from_slice(&[(-0.024, 0.008), (-0.010, -0.002), (0.010, -0.002), (0.024, 0.008)]),
            }
            for &(ox, oz) in &offsets {
                let mut wpts = Vec::with_capacity(pts.len());
                for i in 0..pts.len() {
                    let tang = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
                    let side = tang.cross(Vec3::Z).normalize_or_zero();
                    wpts.push(pts[i] + side * ox + Vec3::Z * oz);
                }
                m.append_tube(&wpts, 0.0038, 6);
            }
            // Cross-tie hoops every 0.05 W (§3.2)
            let mut next_tie = 0.05f32;
            for (i, smp) in samples.iter().enumerate() {
                if smp.s >= next_tie && i + 1 < pts.len() {
                    let tang = (pts[i + 1] - pts[i.saturating_sub(1)]).normalize_or_zero();
                    let side = tang.cross(Vec3::Z).normalize_or_zero();
                    let hoop = [
                        pts[i] - side * 0.024 + Vec3::Z * 0.012,
                        pts[i] - side * 0.012 - Vec3::Z * 0.004,
                        pts[i] + side * 0.012 - Vec3::Z * 0.004,
                        pts[i] + side * 0.024 + Vec3::Z * 0.012,
                    ];
                    m.append_tube(&hoop, 0.003, 5);
                    next_tie += 0.05;
                }
            }
        }
        PathStyle::Helix { .. } => {
            if !rails_only {
                return m;
            }
            let pts: Vec<Vec3> = samples.iter().map(|smp| to3(smp.s)).collect();
            for &(ox, oz) in &[(-0.018, 0.0), (0.0, -0.010), (0.018, 0.0)] {
                let mut wpts = Vec::with_capacity(pts.len());
                for i in 0..pts.len() {
                    let tang = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
                    let side = tang.cross(Vec3::Z).normalize_or_zero();
                    wpts.push(pts[i] + side * ox + Vec3::Z * oz);
                }
                m.append_tube(&wpts, 0.0036, 6);
            }
            // Cross-ties along helix
            for i in (0..pts.len()).step_by(5) {
                let tang = (pts[(i + 1).min(pts.len() - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
                let side = tang.cross(Vec3::Z).normalize_or_zero();
                m.append_tube(&[pts[i] - side * 0.020, pts[i] - Vec3::Z * 0.010, pts[i] + side * 0.020], 0.0028, 5);
            }
            // 3 vertical brass support posts
            for &u in &[0.15, 0.45, 0.72] {
                let p = to3(u * tp.total_len);
                m.append_tube(&[Vec3::new(p.x, p.y, 0.0), Vec3::new(p.x, p.y, p.z - 0.012)], 0.005, 6);
            }
        }
        PathStyle::Subway | PathStyle::Lift => {
            if !rails_only {
                let pts: Vec<Vec3> = samples.iter().map(|smp| to3(smp.s)).collect();
                m.append_tube(&pts, 0.028, 10);
            }
        }
    }
    m
}

/// Displaced icosphere for kiuas stones & faceted gold nugget bumpers.
pub fn displaced_rock_mesh(radius: f32, seed: u32, amp: f32, flat_shaded: bool) -> MeshData {
    let mut m = uv_sphere(radius, 8, 12);
    for v in &mut m.vertices {
        let p = Vec3::from_array(v.pos).normalize_or_zero();
        let h = ((p.x * 7.3 + seed as f32 * 1.3).sin()
            * (p.y * 6.1 + seed as f32 * 0.7).cos()
            + (p.z * 8.9 + p.x * 3.1).sin())
            * 0.5;
        let np = p * radius * (1.0 + amp * h);
        v.pos = np.to_array();
    }
    if flat_shaded {
        m.compute_flat_normals();
    }
    m
}

/// Kiuas stove bumper body (9 stones welded in a ring + steel skirt).
pub fn kiuas_stones_mesh() -> MeshData {
    let mut m = MeshData::new();
    for i in 0..9 {
        let a = i as f32 / 9.0 * core::f32::consts::TAU;
        let stone = displaced_rock_mesh(0.017, i * 17 + 3, 0.22, true);
        let xf = Mat4::from_translation(Vec3::new(a.cos() * 0.029, a.sin() * 0.029, 0.036));
        m.append_transformed(&stone, xf);
    }
    m
}

/// Bumper dome cap (ember glass dome / buoy banded dome).
pub fn bumper_cap_mesh(r: f32, h: f32) -> MeshData {
    let mut m = MeshData::new();
    let prof = [
        (r * 1.02, 0.0),
        (r * 0.98, h * 0.28),
        (r * 0.80, h * 0.65),
        (r * 0.48, h * 0.90),
        (0.0, h),
    ];
    m.append_lathe(&prof, 20, 0.0);
    m
}

/// Bumper lower metallic skirt ring.
pub fn bumper_skirt_mesh(r: f32) -> MeshData {
    let mut m = MeshData::new();
    let prof = [(r * 1.08, 0.0), (r * 1.12, 0.012), (r * 0.85, 0.022), (r * 0.72, 0.022)];
    m.append_lathe(&prof, 20, 0.0);
    m
}

/// Recessed scoop / drop-hole chrome/brass torus rim.
pub fn hole_rim_mesh(r: f32) -> MeshData {
    let mut m = MeshData::new();
    m.append_torus(r, 0.006, 20, 8);
    m
}

/// Plasma turbine (hub + 6 swept twisted blades).
pub fn plasma_turbine_mesh() -> MeshData {
    let mut m = MeshData::new();
    let hub = [(0.0, -0.052), (0.014, -0.048), (0.016, 0.0), (0.014, 0.048), (0.0, 0.052)];
    let mut hm = MeshData::new();
    hm.append_lathe(&hub, 12, 0.0);
    m.append_transformed(&hm, Mat4::from_rotation_y(core::f32::consts::FRAC_PI_2));
    for i in 0..6 {
        let a = i as f32 / 6.0 * core::f32::consts::TAU;
        let xf = Mat4::from_rotation_x(a) * Mat4::from_rotation_y(0.32);
        let mut b = MeshData::new();
        b.append_box(Vec3::new(0.0, 0.0, 0.020), Vec3::new(0.048, 0.0025, 0.015), [1.0, 1.0]);
        m.append_transformed(&b, xf);
    }
    m
}

/// Vault Wheel Door (riveted brass disc with 6 spokes + hub).
pub fn vault_wheel_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Outer rim torus upright
    let mut rim = MeshData::new();
    rim.append_torus(0.042, 0.007, 24, 8);
    m.append_transformed(&rim, Mat4::from_rotation_x(core::f32::consts::FRAC_PI_2));
    // Backing disc
    let mut disc = MeshData::new();
    disc.append_lathe(&[(0.0, -0.007), (0.040, -0.007), (0.040, 0.007), (0.0, 0.007)], 24, 0.0);
    m.append_transformed(&disc, Mat4::from_rotation_x(core::f32::consts::FRAC_PI_2));
    // 6 wheel spokes protruding forward
    for i in 0..6 {
        let a = i as f32 / 6.0 * core::f32::consts::TAU;
        let xf = Mat4::from_translation(Vec3::new(0.0, -0.012, 0.0)) * Mat4::from_rotation_y(a);
        let mut sp = MeshData::new();
        sp.append_box(Vec3::new(0.0, 0.0, 0.024), Vec3::new(0.0045, 0.0045, 0.024), [0.5, 1.0]);
        m.append_transformed(&sp, xf);
    }
    m
}

/// Lathe-turned brass bell for Archipelago Express Bell Tower scoop.
pub fn brass_bell_mesh() -> MeshData {
    let mut m = MeshData::new();
    let prof = [
        (0.032, -0.048),
        (0.024, -0.036),
        (0.018, -0.020),
        (0.015, -0.006),
        (0.008, 0.0),
        (0.0, 0.004),
    ];
    m.append_lathe(&prof, 18, 0.0);
    m
}

/// 4-post brass tower frame for Bell Tower.
pub fn bell_tower_frame_mesh() -> MeshData {
    let mut m = MeshData::new();
    for &(sx, sy) in &[(-0.038, -0.038), (0.038, -0.038), (0.038, 0.038), (-0.038, 0.038)] {
        m.append_tube(&[Vec3::new(sx, sy, 0.0), Vec3::new(sx * 0.72, sy * 0.72, 0.135)], 0.0045, 6);
    }
    // Top roof collar
    m.append_box(Vec3::new(0.0, 0.0, 0.135), Vec3::new(0.034, 0.034, 0.006), [1.0, 1.0]);
    m
}

/// Brass Ferry Lift cage (4 vertical tubes + 3 rings + top ferry plate).
pub fn ferry_lift_cage_mesh() -> MeshData {
    let mut m = MeshData::new();
    for i in 0..4 {
        let a = i as f32 * core::f32::consts::FRAC_PI_2 + 0.78;
        let x = a.cos() * 0.038;
        let y = a.sin() * 0.038;
        m.append_tube(&[Vec3::new(x, y, 0.0), Vec3::new(x, y, 0.25)], 0.0038, 6);
    }
    for &hz in &[0.06, 0.14, 0.23] {
        let mut ring = MeshData::new();
        ring.append_torus(0.038, 0.0035, 18, 6);
        m.append_transformed(&ring, Mat4::from_translation(Vec3::new(0.0, 0.0, hz)));
    }
    m.append_box(Vec3::new(0.0, 0.0, 0.26), Vec3::new(0.032, 0.012, 0.014), [1.0, 1.0]);
    m
}

/// Dynamite 3-stick bundle mesh.
pub fn dynamite_bundle_mesh() -> MeshData {
    let mut m = MeshData::new();
    for &ox in &[-0.011, 0.0, 0.011] {
        let mut st = MeshData::new();
        st.append_lathe(&[(0.0, 0.0), (0.0065, 0.0), (0.0065, 0.048), (0.0, 0.048)], 8, 0.0);
        m.append_transformed(&st, Mat4::from_translation(Vec3::new(ox, 0.0, 0.0)));
    }
    m
}

/// Timber portal arch for Canyon Vault mine-shaft ramp.
pub fn mine_arch_mesh() -> MeshData {
    let mut m = MeshData::new();
    m.append_box(Vec3::new(-0.042, 0.0, 0.036), Vec3::new(0.008, 0.008, 0.036), [0.3, 1.0]);
    m.append_box(Vec3::new(0.042, 0.0, 0.036), Vec3::new(0.008, 0.008, 0.036), [0.3, 1.0]);
    m.append_box(Vec3::new(0.0, 0.0, 0.074), Vec3::new(0.056, 0.009, 0.009), [1.0, 0.3]);
    m
}

/// Flat translucent insert disc sitting just above the playfield surface (+0.0012 W)
/// so each playfield insert independently glows, blinks, pulses, and blooms!
pub fn insert_shape_mesh(shape: InsertShape, radius: f32) -> MeshData {
    let mut m = MeshData::new();
    let z = 0.0014;
    let pts: Vec<Vec2> = match shape {
        InsertShape::Circle | InsertShape::Ring | InsertShape::Leaf => {
            (0..16)
                .map(|i| {
                    let a = i as f32 / 16.0 * core::f32::consts::TAU;
                    let sx = if shape == InsertShape::Leaf { 0.65 } else { 1.0 };
                    Vec2::new(a.cos() * radius * sx, a.sin() * radius)
                })
                .collect()
        }
        InsertShape::ArrowUp => vec![
            Vec2::new(0.0, radius * 1.15),
            Vec2::new(radius * 0.85, -radius * 0.25),
            Vec2::new(radius * 0.35, -radius * 0.25),
            Vec2::new(radius * 0.35, -radius * 1.0),
            Vec2::new(-radius * 0.35, -radius * 1.0),
            Vec2::new(-radius * 0.35, -radius * 0.25),
            Vec2::new(-radius * 0.85, -radius * 0.25),
        ],
        InsertShape::ArrowDown => vec![
            Vec2::new(0.0, -radius * 1.15),
            Vec2::new(-radius * 0.85, radius * 0.25),
            Vec2::new(radius * 0.85, radius * 0.25),
        ],
        InsertShape::Diamond => vec![
            Vec2::new(0.0, radius * 1.15),
            Vec2::new(radius * 0.78, 0.0),
            Vec2::new(0.0, -radius * 1.15),
            Vec2::new(-radius * 0.78, 0.0),
        ],
        InsertShape::Shield => vec![
            Vec2::new(-radius * 0.85, radius * 0.70),
            Vec2::new(radius * 0.85, radius * 0.70),
            Vec2::new(radius * 0.78, -radius * 0.25),
            Vec2::new(0.0, -radius * 1.0),
            Vec2::new(-radius * 0.78, -radius * 0.25),
        ],
        InsertShape::Chevron => vec![
            Vec2::new(0.0, radius * 1.0),
            Vec2::new(radius * 0.95, -radius * 0.15),
            Vec2::new(radius * 0.55, -radius * 0.55),
            Vec2::new(0.0, radius * 0.20),
            Vec2::new(-radius * 0.55, -radius * 0.55),
            Vec2::new(-radius * 0.95, -radius * 0.15),
        ],
        InsertShape::Star => {
            (0..10)
                .map(|i| {
                    let a = i as f32 / 10.0 * core::f32::consts::TAU + core::f32::consts::FRAC_PI_2;
                    let r = if i % 2 == 0 { radius * 1.15 } else { radius * 0.48 };
                    Vec2::new(a.cos() * r, a.sin() * r)
                })
                .collect()
        }
        InsertShape::GlyphT | InsertShape::GlyphN | InsertShape::GlyphBang => vec![
            Vec2::new(-radius * 0.75, -radius * 0.75),
            Vec2::new(radius * 0.75, -radius * 0.75),
            Vec2::new(radius * 0.75, radius * 0.75),
            Vec2::new(-radius * 0.75, radius * 0.75),
        ],
    };

    if shape == InsertShape::Ring {
        m.append_torus(radius, radius * 0.16, 22, 6);
        for v in &mut m.vertices {
            v.pos[2] = z + v.pos[2] * 0.25;
        }
        return m;
    }

    let c = m.push_v(Vec3::new(0.0, 0.0, z), Vec3::Z, Vec3::X, [0.5, 0.5]);
    let start = m.vertices.len() as u32;
    for p in &pts {
        m.push_v(
            Vec3::new(p.x, p.y, z),
            Vec3::Z,
            Vec3::X,
            [p.x / radius * 0.5 + 0.5, p.y / radius * 0.5 + 0.5],
        );
    }
    let n = pts.len() as u32;
    for i in 0..n {
        let j = (i + 1) % n;
        m.push_tri(c, start + i, start + j);
    }
    m
}

/// Generates a 3D post mesh (rubber skirt + chrome shaft + top nut).
pub fn post_mesh(r: f32, h: f32) -> MeshData {
    let mut m = MeshData::new();
    let prof = [
        (r * 1.15, 0.0),
        (r * 1.15, h * 0.45),
        (r * 0.75, h * 0.55),
        (r * 0.70, h * 0.85),
        (r * 0.95, h * 0.90),
        (0.0, h),
    ];
    m.append_lathe(&prof, 12, 0.0);
    m
}

/// Build static wall geometry from all Wall/Rubber segments in a deck.
pub fn build_deck_walls_mesh(colliders: &[crate::physics::Collider], z_fn: impl Fn(f32) -> f32) -> MeshData {
    let mut m = MeshData::new();
    for col in colliders {
        match col.kind {
            crate::physics::ColliderKind::Wall | crate::physics::ColliderKind::Rubber => match col.shape {
                crate::physics::Shape::Segment { a, b, thick } => {
                    let pa = Vec3::new(a.x, 2.0 - a.y, z_fn(a.y * 0.5));
                    let pb = Vec3::new(b.x, 2.0 - b.y, z_fn(b.y * 0.5));
                    // Skip bottom drain apron stop hidden under lockbar
                    if a.y > 1.98 && b.y > 1.98 {
                        continue;
                    }
                    let h = if col.kind == crate::physics::ColliderKind::Rubber { 0.032 } else { 0.048 };
                    append_wall_seg(&mut m, pa, pb, thick.max(0.0055), h);
                }
                crate::physics::Shape::Circle { c, r } => {
                    let pm = post_mesh(r, 0.056);
                    let z = z_fn(c.y * 0.5);
                    m.append_transformed(&pm, Mat4::from_translation(Vec3::new(c.x, 2.0 - c.y, z)));
                }
                crate::physics::Shape::Arc { c, r, a0, a1, thick } => {
                    let segs = 20usize;
                    let h = if col.kind == crate::physics::ColliderKind::Rubber { 0.032 } else { 0.048 };
                    let mut prev = Vec3::new(c.x + r * a0.cos(), 2.0 - (c.y + r * a0.sin()), z_fn((c.y + r * a0.sin()) * 0.5));
                    for i in 1..=segs {
                        let a = a0 + (a1 - a0) * (i as f32 / segs as f32);
                        let cur = Vec3::new(c.x + r * a.cos(), 2.0 - (c.y + r * a.sin()), z_fn((c.y + r * a.sin()) * 0.5));
                        append_wall_seg(&mut m, prev, cur, thick.max(0.0055), h);
                        prev = cur;
                    }
                }
            },
            _ => {}
        }
    }
    m
}

/// Build slingshot triangular covers mesh for a deck.
pub fn build_slingshots_mesh() -> MeshData {
    let mut m = MeshData::new();
    // Left and right lower slingshot triangles matching shell.rs (0.20,0.72)-(0.20,0.805)-(0.27,0.840)
    let l = [Vec2::new(0.20, 2.0 - 1.44), Vec2::new(0.20, 2.0 - 1.61), Vec2::new(0.27, 2.0 - 1.68)];
    let r = [Vec2::new(0.70, 2.0 - 1.44), Vec2::new(0.70, 2.0 - 1.61), Vec2::new(0.63, 2.0 - 1.68)];
    m.append_transformed(&slingshot_mesh(l[0], l[1], l[2], 0.004, 0.042), Mat4::IDENTITY);
    m.append_transformed(&slingshot_mesh(r[0], r[1], r[2], 0.004, 0.042), Mat4::IDENTITY);
    m
}

pub fn build_unit_box() -> MeshData {
    let mut m = MeshData::new();
    m.append_box(Vec3::ZERO, Vec3::splat(0.5), [1.0, 1.0]);
    m
}

pub fn build_neon_tube(left: bool) -> MeshData {
    let mut m = MeshData::new();
    let x = if left { 0.024 } else { 0.880 };
    let pts = [
        Vec3::new(x, 1.05, 0.075),
        Vec3::new(x, 1.45, 0.088),
        Vec3::new(x, 1.80, 0.115),
        Vec3::new(if left { 0.11 } else { 0.79 }, 1.94, 0.125),
    ];
    m.append_tube(&pts, 0.0065, 8);
    m
}

pub fn build_quat_rot_z(angle_z: f32) -> Mat4 {
    Mat4::from_quat(Quat::from_rotation_z(angle_z))
}

/// Real Williams/Stern-style stationary one-way wire gate frame:
/// 2 vertical mounting posts with rounded caps + horizontal top hinge bar at z = 0.050.
/// Built in gate-local space centered at (0, 0, 0), spanning X in [-len/2, +len/2].
pub fn wire_gate_frame_mesh(len: f32) -> MeshData {
    let mut m = MeshData::new();
    let half = (len * 0.5).max(0.015);
    let hinge_z = 0.050;
    let post_h = 0.056;
    for sx in [-half, half] {
        let pm = post_mesh(0.0046, post_h);
        m.append_transformed(&pm, Mat4::from_translation(Vec3::new(sx, 0.0, 0.0)));
    }
    // Top hinge crossbar joining the two posts
    m.append_tube(
        &[Vec3::new(-half, 0.0, hinge_z), Vec3::new(half, 0.0, hinge_z)],
        0.0028,
        8,
    );
    m
}

/// Real swinging U-shaped wire-frame gate loop in **hinge-local** coordinates:
/// origin sits on the top hinge bar (0, 0, 0), hanging down to -0.041 with rounded wire bends.
/// Rotating around local +X swings the wire loop cleanly open in the allowed travel direction.
pub fn wire_gate_loop_mesh(len: f32) -> MeshData {
    let mut m = MeshData::new();
    let hw = ((len * 0.5) - 0.008).max(0.010);
    let drop = -0.040;
    let cr = 0.008f32.min(hw * 0.6);
    // Double-ribbed U-loop wire profile (outer U + center brace when wide enough)
    let pts = [
        Vec3::new(-hw, 0.0, 0.0),
        Vec3::new(-hw, 0.0, drop + cr),
        Vec3::new(-hw + cr * 0.35, 0.0, drop + cr * 0.25),
        Vec3::new(-hw + cr, 0.0, drop),
        Vec3::new(hw - cr, 0.0, drop),
        Vec3::new(hw - cr * 0.35, 0.0, drop + cr * 0.25),
        Vec3::new(hw, 0.0, drop + cr),
        Vec3::new(hw, 0.0, 0.0),
    ];
    m.append_tube(&pts, 0.0026, 8);
    // Small hinge barrel collar sleeves on the crossbar
    for sx in [-hw, hw] {
        m.append_tube(
            &[Vec3::new(sx - 0.004, 0.0, 0.0), Vec3::new(sx + 0.004, 0.0, 0.0)],
            0.0038,
            8,
        );
    }
    if len > 0.085 {
        m.append_tube(&[Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, drop)], 0.0022, 6);
    }
    m
}
