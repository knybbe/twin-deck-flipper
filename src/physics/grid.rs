use crate::physics::{Collider, Vec2, BALL_R};

const CELL_SIZE: f32 = 0.1;
const COLS: usize = 12; // x in [0, 1.2]
const ROWS: usize = 22; // y in [0, 2.2]

#[derive(Clone, Debug)]
pub struct Grid {
    cells: Vec<Vec<usize>>,
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}

impl Grid {
    pub fn new() -> Self {
        Self {
            cells: vec![Vec::new(); COLS * ROWS],
        }
    }

    pub fn clear(&mut self) {
        for c in &mut self.cells {
            c.clear();
        }
    }

    /// Rebuilds the spatial grid for static colliders on `deck`, padded by `BALL_R + 0.01`.
    pub fn rebuild(&mut self, colliders: &[Collider], deck: crate::physics::Deck) {
        self.clear();
        let pad = BALL_R + 0.01;
        for (idx, col) in colliders.iter().enumerate() {
            if col.deck != deck || col.is_dynamic() {
                continue;
            }
            let (mn, mx) = col.aabb(pad);
            let (x0, y0) = cell_coords(mn);
            let (x1, y1) = cell_coords(mx);
            for cy in y0..=y1 {
                for cx in x0..=x1 {
                    self.cells[cy * COLS + cx].push(idx);
                }
            }
        }
    }

    /// Walks every cell overlapping `AABB(a, b) ± pad`, deduplicating via `stamps`/`stamp_id` with no cap.
    pub fn query_swept(
        &self,
        a: Vec2,
        b: Vec2,
        pad: f32,
        stamps: &mut [u32],
        stamp_id: u32,
        out: &mut Vec<usize>,
    ) {
        out.clear();
        let mn = Vec2::new(a.x.min(b.x) - pad, a.y.min(b.y) - pad);
        let mx = Vec2::new(a.x.max(b.x) + pad, a.y.max(b.y) + pad);
        let (x0, y0) = cell_coords(mn);
        let (x1, y1) = cell_coords(mx);
        for cy in y0..=y1 {
            let row = cy * COLS;
            for cx in x0..=x1 {
                for &idx in &self.cells[row + cx] {
                    if stamps[idx] != stamp_id {
                        stamps[idx] = stamp_id;
                        out.push(idx);
                    }
                }
            }
        }
    }
}

#[inline]
fn cell_coords(p: Vec2) -> (usize, usize) {
    let cx = ((p.x / CELL_SIZE).floor() as isize).clamp(0, (COLS - 1) as isize) as usize;
    let cy = ((p.y / CELL_SIZE).floor() as isize).clamp(0, (ROWS - 1) as isize) as usize;
    (cx, cy)
}
