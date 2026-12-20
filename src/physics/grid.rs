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

    pub fn rebuild(&mut self, colliders: &[Collider], deck: crate::physics::Deck) {
        self.clear();
        for (idx, col) in colliders.iter().enumerate() {
            if col.deck != deck {
                continue;
            }
            let (mn, mx) = col.aabb(BALL_R);
            let (x0, y0) = cell_coords(mn);
            let (x1, y1) = cell_coords(mx);
            for cy in y0..=y1 {
                for cx in x0..=x1 {
                    self.cells[cy * COLS + cx].push(idx);
                }
            }
        }
    }

    pub fn query(&self, pos: Vec2, out: &mut Vec<usize>) {
        out.clear();
        let (cx, cy) = cell_coords(pos);
        out.extend_from_slice(&self.cells[cy * COLS + cx]);
    }
}

#[inline]
fn cell_coords(p: Vec2) -> (usize, usize) {
    let cx = ((p.x / CELL_SIZE).floor() as isize).clamp(0, (COLS - 1) as isize) as usize;
    let cy = ((p.y / CELL_SIZE).floor() as isize).clamp(0, (ROWS - 1) as isize) as usize;
    (cx, cy)
}
