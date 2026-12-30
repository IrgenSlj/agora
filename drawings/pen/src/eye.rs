//! The eye: what it sees, and the order to draw blocks in, those behind first.
use crate::{Lens, P3};

/// The low and the high corner of what a solid fills.
pub type Block = (P3, P3);

/// The eye: where it stands and what it sees of each axis.
pub struct Eye {
    pub lens: Lens,
    pub dir: P3,
}

const EPS: f64 = 1e-7;

impl Eye {
    pub fn new(lens: Lens) -> Eye {
        Eye {
            dir: lens.dir(),
            lens,
        }
    }
    pub fn at(&self, p: P3) -> (f64, f64) {
        self.lens.at(p)
    }
    pub fn sees(&self, n: P3) -> bool {
        n[0] * self.dir[0] + n[1] * self.dir[1] + n[2] * self.dir[2] > 1e-6
    }
    /// Whether the two shadows on the page meet: both are hexagons with the same edge directions.
    fn meet(&self, a: &Block, b: &Block) -> bool {
        let ax = |k: usize| (self.lens.axes[2 * k], self.lens.axes[2 * k + 1]);
        (0..3).all(|k| {
            let (x, y) = ax(k);
            if x.abs() + y.abs() < 1e-9 {
                return true;
            }
            let (mut far, mut room) = (0.0, 0.0);
            for j in 0..3 {
                let p = ax(j);
                let s = -y * p.0 + x * p.1;
                far += s * (b.0[j] + b.1[j] - a.0[j] - a.1[j]) / 2.0;
                room += s.abs() * (a.1[j] - a.0[j] + b.1[j] - b.0[j]) / 2.0;
            }
            far.abs() < room - EPS
        })
    }
    /// Whether some plane has `p` wholly on the eye's side and `q` on the other.
    fn in_front(&self, p: &Block, q: &Block) -> bool {
        (0..3).any(|k| {
            (self.dir[k] > EPS && p.0[k] >= q.1[k] - 1e-6)
                || (self.dir[k] < -EPS && p.1[k] <= q.0[k] + 1e-6)
        })
    }
    /// Every block after those it may hide. The second value counts rings it had to break.
    pub fn order(&self, blocks: impl Iterator<Item = Block>) -> (Vec<usize>, usize) {
        let blocks: Vec<Block> = blocks.collect();
        let n = blocks.len();
        let hides = |a: usize, b: usize| {
            let (a, b) = (&blocks[a], &blocks[b]);
            self.in_front(b, a) && !self.in_front(a, b) && self.meet(a, b)
        };
        let depth = |i: usize| {
            let s = &blocks[i];
            (0..3).map(|k| (s.0[k] + s.1[k]) * self.dir[k]).sum::<f64>()
        };
        let mut waits = vec![0usize; n];
        let mut over: Vec<Vec<usize>> = vec![Vec::new(); n];
        for a in 0..n {
            for b in 0..n {
                if a != b && hides(a, b) {
                    over[a].push(b);
                    waits[b] += 1;
                }
            }
        }
        let mut by: Vec<usize> = (0..n).collect();
        by.sort_by(|&a, &b| depth(a).total_cmp(&depth(b)).then(a.cmp(&b)));
        let (mut out, mut done, mut rings) = (Vec::with_capacity(n), vec![false; n], 0);
        while out.len() < n {
            let free = by.iter().copied().find(|&i| !done[i] && waits[i] == 0);
            let i = free.unwrap_or_else(|| {
                rings += 1;
                by.iter().copied().find(|&i| !done[i]).unwrap_or(0)
            });
            done[i] = true;
            out.push(i);
            for &b in &over[i] {
                waits[b] = waits[b].saturating_sub(1);
            }
        }
        (out, rings)
    }
}
