use crate::tables::geom3::PITCH_RAD;
use glam::{Mat4, Vec3, Vec4};

#[derive(Clone, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub fov_y: f32,
    pub aspect: f32,
    pub near: f32,
    pub far: f32,
    pub view: Mat4,
    pub proj: Mat4,
    pub view_proj: Mat4,
}

impl Default for Camera {
    fn default() -> Self {
        Self::fit_cabinet(16.0 / 9.0, 0.0, 0.0)
    }
}

/// Transform a table-frame point [X, Y, Z] into tilted world space (R_x(+6.5 deg) * table).
#[inline]
pub fn table_to_world(p: Vec3) -> Vec3 {
    let (s, c) = PITCH_RAD.sin_cos();
    Vec3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

#[inline]
pub fn table_rotation_mat() -> Mat4 {
    Mat4::from_rotation_x(PITCH_RAD)
}

impl Camera {
    /// Solves a fixed perspective camera behind the lockbar looking up the tilted cabinet
    /// so the FULL cabinet (both decks, flippers, lockbar, rails, plunger, back wall) fits
    /// cleanly inside any viewport aspect ratio with zero clipping.
    pub fn fit_cabinet(aspect: f32, shake_x: f32, shake_y: f32) -> Self {
        let aspect = aspect.clamp(0.35, 3.8);

        // Cabinet outer bounding box in table coordinates (slightly padded around lockbar & rails)
        let corners_table = [
            Vec3::new(-0.075, -0.115, -0.02),
            Vec3::new(1.075, -0.115, -0.02),
            Vec3::new(-0.075, 2.06, -0.02),
            Vec3::new(1.075, 2.06, -0.02),
            Vec3::new(-0.075, -0.115, 0.14),
            Vec3::new(1.075, -0.115, 0.14),
            Vec3::new(-0.075, 2.06, 0.45),
            Vec3::new(1.075, 2.06, 0.45),
        ];
        let corners: [Vec3; 8] = corners_table.map(table_to_world);

        // Portrait phones view slightly steeper so upper deck doesn't hide too much lower deck;
        // desktop landscape uses dramatic ~48-52 deg player perspective.
        let (fov_deg, elev_deg, pad_top, pad_bot, pad_side) = if aspect < 0.78 {
            // Mobile portrait: fit full width cleanly while leaving compact HUD header and bottom flipper bar margin
            (40.0f32, 59.0f32, 0.12f32, 0.14f32, 0.05f32)
        } else if aspect < 1.15 {
            (40.0f32, 55.0f32, 0.10f32, 0.10f32, 0.05f32)
        } else {
            (38.0f32, 48.0f32, 0.08f32, 0.06f32, 0.05f32)
        };
        let fov_y = fov_deg.to_radians();
        let elev = elev_deg.to_radians();

        let target_base = table_to_world(Vec3::new(0.50, 0.96, 0.10));
        // Shift camera aim slightly lower/higher to balance top & bottom padding
        let dir_from_target = Vec3::new(0.0, -elev.cos(), elev.sin()).normalize();
        let up = Vec3::Z;

        let allowed_x = 1.0 - 2.0 * pad_side;
        let ndc_top_max = 1.0 - 2.0 * pad_top;
        let ndc_bot_min = -1.0 + 2.0 * pad_bot;
        let target_ndc_y_mid = 0.5 * (ndc_top_max + ndc_bot_min);

        let proj = Mat4::perspective_rh(fov_y, aspect, 0.15, 25.0);

        // Binary search exact distance so all 8 cabinet corners fit inside NDC margins
        let mut lo = 1.4f32;
        let mut hi = 9.0f32;
        for _ in 0..22 {
            let mid = 0.5 * (lo + hi);
            let eye = target_base + dir_from_target * mid;
            let view = Mat4::look_at_rh(eye, target_base, up);
            let vp = proj * view;

            let mut max_abs_x = 0.0f32;
            let mut min_y = f32::MAX;
            let mut max_y = f32::MIN;
            let mut any_behind = false;

            for &c in &corners {
                let clip = vp * Vec4::from((c, 1.0));
                if clip.w <= 0.1 {
                    any_behind = true;
                    break;
                }
                let nx = clip.x / clip.w;
                let ny = clip.y / clip.w;
                max_abs_x = max_abs_x.max(nx.abs());
                min_y = min_y.min(ny);
                max_y = max_y.max(ny);
            }

            let half_h = 0.5 * (max_y - min_y);
            let allowed_half_h = 0.5 * (ndc_top_max - ndc_bot_min);
            if any_behind || max_abs_x > allowed_x || half_h > allowed_half_h {
                lo = mid;
            } else {
                hi = mid;
            }
        }

        let dist = hi;
        // Center cabinet vertically within [ndc_bot_min, ndc_top_max]
        let eye_init = target_base + dir_from_target * dist;
        let vp_init = proj * Mat4::look_at_rh(eye_init, target_base, up);
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for &c in &corners {
            let clip = vp_init * Vec4::from((c, 1.0));
            let ny = clip.y / clip.w;
            min_y = min_y.min(ny);
            max_y = max_y.max(ny);
        }
        let y_shift_ndc = target_ndc_y_mid - 0.5 * (min_y + max_y);
        let half_frustum_h = dist * (0.5 * fov_y).tan();
        let cam_forward = -dir_from_target;
        let cam_right = cam_forward.cross(up).normalize();
        let cam_up = cam_right.cross(cam_forward).normalize();
        let target = target_base - cam_up * (y_shift_ndc * half_frustum_h)
            + Vec3::new(shake_x, shake_y, 0.0);
        let eye = target + dir_from_target * dist;

        let view = Mat4::look_at_rh(eye, target, up);
        let view_proj = proj * view;

        Self {
            eye,
            target,
            up,
            fov_y,
            aspect,
            near: 0.15,
            far: 25.0,
            view,
            proj,
            view_proj,
        }
    }

    /// Returns true if every cabinet bounding corner lies inside clip frustum [-1,1]x[-1,1]x[0,1].
    pub fn cabinet_fully_visible(&self) -> bool {
        let corners_table = [
            Vec3::new(-0.06, -0.10, 0.0),
            Vec3::new(1.06, -0.10, 0.0),
            Vec3::new(-0.06, 2.02, 0.0),
            Vec3::new(1.06, 2.02, 0.0),
            Vec3::new(-0.06, -0.10, 0.12),
            Vec3::new(1.06, -0.10, 0.12),
            Vec3::new(-0.06, 2.02, 0.44),
            Vec3::new(1.06, 2.02, 0.44),
        ];
        for c in corners_table {
            let clip = self.view_proj * Vec4::from((table_to_world(c), 1.0));
            if clip.w <= 0.0 {
                return false;
            }
            let nx = clip.x / clip.w;
            let ny = clip.y / clip.w;
            let nz = clip.z / clip.w;
            if !(-1.0..=1.0).contains(&nx) || !(-1.0..=1.0).contains(&ny) || !(0.0..=1.0).contains(&nz) {
                return false;
            }
        }
        true
    }

    /// Orthographic view-projection matrix for the directional key light shadow map.
    pub fn light_view_proj(is_dark: bool) -> (Mat4, Vec3) {
        let light_dir = if is_dark {
            Vec3::new(-0.34, -0.26, 0.90).normalize()
        } else {
            Vec3::new(-0.30, -0.22, 0.93).normalize()
        };
        let center = table_to_world(Vec3::new(0.50, 0.98, 0.08));
        let eye = center + light_dir * 3.8;
        let view = Mat4::look_at_rh(eye, center, Vec3::Y);
        let proj = Mat4::orthographic_rh(-0.90, 0.90, -1.25, 1.25, 1.0, 6.5);
        (proj * view, light_dir)
    }
}
