//! June as a factory: one request rides through her machines, over a cabinet that is the vault.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
pub mod draw;
pub mod geom;
pub mod parts;
pub mod plan;

pen::page!();

#[cfg(test)]
mod tests {
    use super::*;
    use draw::{Now, draw};
    use pen::Camera;
    use plan::Plan;

    fn frames(p: &Plan) -> impl Iterator<Item = (f64, f64, usize, f64)> + '_ {
        (0..24).flat_map(move |y| {
            [15.0, 28.0, 60.0].into_iter().flat_map(move |t| {
                (0..p.legs.len())
                    .flat_map(move |s| [0.0, 0.37, 1.0].map(|k| (f64::from(y) * 15.0, t, s, k)))
            })
        })
    }

    /// The page writes each frame into the shapes of the first, so their number never changes.
    #[test]
    fn every_frame_has_as_many_shapes() {
        for k in 0..1 {
            let p = plan::factory();
            let mut counts = std::collections::BTreeSet::new();
            for (yaw, pitch, step, t) in frames(&p) {
                let c = Camera {
                    yaw,
                    pitch,
                    zoom: 0.5,
                    pan: (0.0, 0.0),
                };
                counts.insert(draw(&p, &c, &Now { step, t, beat: t }).shapes.len());
            }
            assert_eq!(counts.len(), 1, "draft {k}: {counts:?}");
        }
    }

    /// No two solids share room, or no order could be right.
    #[test]
    fn solids_stand_apart() {
        let mut wrong = Vec::new();
        for k in 0..1 {
            let p = plan::factory();
            for (i, a) in p.solids.iter().enumerate() {
                for b in &p.solids[i + 1..] {
                    let meet = (0..3).all(|k| a.lo[k] < b.hi[k] - 1e-6 && b.lo[k] < a.hi[k] - 1e-6);
                    if meet {
                        wrong.push(format!(
                            "draft {k}: parts {} and {}: {:.1?} {:.1?} / {:.1?} {:.1?}",
                            a.part, b.part, a.lo, a.hi, b.lo, b.hi
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn no_ring_has_to_be_broken_while_nothing_moves() {
        for k in 0..1 {
            let p = plan::factory();
            for yaw in 0..360 {
                let c = Camera {
                    yaw: f64::from(yaw),
                    pitch: 28.0,
                    zoom: 0.5,
                    pan: (0.0, 0.0),
                };
                assert_eq!(
                    draw(
                        &p,
                        &c,
                        &Now {
                            step: 0,
                            t: 1.0,
                            beat: 1.0
                        }
                    )
                    .rings,
                    0,
                    "draft {k} yaw {yaw}"
                );
            }
        }
    }
}
