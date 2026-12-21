//! A squarified treemap: a rectangle cut into cells whose areas follow the sizes given. Cells
//! are laid in rows along the shorter side; a row grows while that keeps its cells squarer.

/// A rectangle: its corner nearest the origin, then its width and its depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// Across.
    pub x: f64,
    /// Along.
    pub y: f64,
    /// Its extent across.
    pub w: f64,
    /// Its extent along.
    pub d: f64,
}

/// How far the least square cell of a row strays from a square, laid along `side`.
fn worst(row: &[f64], side: f64) -> f64 {
    let s: f64 = row.iter().sum();
    row.iter()
        .map(|r| (side * side * r / (s * s)).max(s * s / (side * side * r)))
        .fold(0.0, f64::max)
}

/// Cuts `r` into one cell per size, in the order given; give them largest first. Sizes are
/// positive; with none, or none above zero, there is nothing to cut.
pub fn squarify(sizes: &[f64], r: Rect) -> Vec<Rect> {
    let total: f64 = sizes.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let areas: Vec<f64> = sizes.iter().map(|v| v / total * r.w * r.d).collect();
    let (mut out, mut rest, mut i) = (Vec::with_capacity(sizes.len()), r, 0);
    while i < areas.len() {
        let short = rest.w.min(rest.d);
        let mut j = i + 1;
        while j < areas.len() && worst(&areas[i..=j], short) <= worst(&areas[i..j], short) {
            j += 1;
        }
        let row = &areas[i..j];
        let sum: f64 = row.iter().sum();
        if rest.w >= rest.d {
            let w = sum / rest.d;
            let mut y = rest.y;
            for a in row {
                out.push(Rect {
                    x: rest.x,
                    y,
                    w,
                    d: a / w,
                });
                y += a / w;
            }
            rest.x += w;
            rest.w -= w;
        } else {
            let d = sum / rest.w;
            let mut x = rest.x;
            for a in row {
                out.push(Rect {
                    x,
                    y: rest.y,
                    w: a / d,
                    d,
                });
                x += a / d;
            }
            rest.y += d;
            rest.d -= d;
        }
        i = j;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    fn square(side: f64) -> Rect {
        Rect {
            x: 1.0,
            y: 2.0,
            w: side,
            d: side,
        }
    }

    #[test]
    fn cells_fill_the_rectangle_in_proportion_without_overlap() {
        let r = Rect {
            x: 0.0,
            y: 0.0,
            w: 6.0,
            d: 4.0,
        };
        let sizes = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0];
        let cells = squarify(&sizes, r);
        assert_eq!(cells.len(), sizes.len());
        for (c, s) in cells.iter().zip(sizes) {
            assert!((c.w * c.d - s).abs() < EPS, "{c:?} for {s}");
            assert!(c.x >= -EPS && c.y >= -EPS);
            assert!(c.x + c.w <= 6.0 + EPS && c.y + c.d <= 4.0 + EPS, "{c:?}");
        }
        for (i, a) in cells.iter().enumerate() {
            for b in &cells[i + 1..] {
                let apart = a.x + a.w <= b.x + EPS
                    || b.x + b.w <= a.x + EPS
                    || a.y + a.d <= b.y + EPS
                    || b.y + b.d <= a.y + EPS;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn one_size_takes_the_whole_rectangle() {
        assert_eq!(squarify(&[5.0], square(3.0)), vec![square(3.0)]);
    }

    #[test]
    fn equal_sizes_in_a_square_come_out_square() {
        for c in squarify(&[1.0; 9], square(3.0)) {
            assert!((c.w - 1.0).abs() < EPS && (c.d - 1.0).abs() < EPS, "{c:?}");
        }
    }

    #[test]
    fn nothing_to_cut_gives_no_cells() {
        assert!(squarify(&[], square(2.0)).is_empty());
        assert!(squarify(&[0.0, 0.0], square(2.0)).is_empty());
    }
}
