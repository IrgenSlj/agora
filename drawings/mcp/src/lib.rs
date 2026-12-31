//! An MCP server as a factory and as an opened cube: a call rides through its machines.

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

    /// Every plan file, in both drawings, with each of its stories.
    fn all() -> Vec<(String, Plan)> {
        let mut out = Vec::new();
        for file in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../plans")).unwrap() {
            let path = file.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            // June's own request is drawn by the crate `june`.
            if path.ends_with("request.plan") {
                continue;
            }
            for story in 0..text.lines().filter(|l| l.starts_with("story ")).count() as u32 {
                for k in 0..2 {
                    out.push((
                        format!(
                            "{} drawing {k} story {story}",
                            path.file_name().unwrap().to_string_lossy()
                        ),
                        plan::plan(&text, k, story),
                    ));
                }
            }
        }
        assert!(out.len() >= 4);
        out
    }

    fn eye(yaw: f64, pitch: f64) -> Camera {
        Camera {
            yaw,
            pitch,
            zoom: 0.5,
            pan: (0.0, 0.0),
        }
    }

    /// The page writes each frame into the shapes of the first, so their number never changes.
    #[test]
    fn every_frame_has_as_many_shapes() {
        for (name, p) in all() {
            let mut counts = std::collections::BTreeSet::new();
            for yaw in (0..360).step_by(45) {
                for step in 0..p.legs.len() {
                    for (t, beat) in [(0.0, 0.0), (0.37, 0.0), (1.0, 0.4), (1.0, 1.0)] {
                        counts.insert(
                            draw(&p, &eye(f64::from(yaw) + 7.0, 28.0), &Now { step, t, beat })
                                .shapes
                                .len(),
                        );
                    }
                }
            }
            assert_eq!(counts.len(), 1, "{name}: {counts:?}");
        }
    }

    /// No two solids share room, or no order could be right.
    #[test]
    fn solids_stand_apart() {
        fn look(name: &str, solids: &[geom::Solid], wrong: &mut Vec<String>) {
            for (i, a) in solids.iter().enumerate() {
                look(name, &a.inside, wrong);
                for b in &solids[i + 1..] {
                    if (0..3).all(|k| a.lo[k] < b.hi[k] - 1e-6 && b.lo[k] < a.hi[k] - 1e-6) {
                        wrong.push(format!(
                            "{name}: parts {} and {}: {:.1?} {:.1?} / {:.1?} {:.1?}",
                            a.part, b.part, a.lo, a.hi, b.lo, b.hi
                        ));
                    }
                }
            }
        }
        let mut wrong = Vec::new();
        all()
            .iter()
            .for_each(|(name, p)| look(name, &p.solids, &mut wrong));
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn no_ring_has_to_be_broken_while_nothing_moves() {
        let plans = all();
        std::thread::scope(|s| {
            for (name, p) in &plans {
                s.spawn(move || {
                    for yaw in (0..360).step_by(3) {
                        assert_eq!(
                            draw(
                                p,
                                &eye(f64::from(yaw), 28.0),
                                &Now {
                                    step: 0,
                                    t: 1.0,
                                    beat: 1.0
                                }
                            )
                            .rings,
                            0,
                            "{name} yaw {yaw}"
                        );
                    }
                });
            }
        });
    }

    /// A step lights a place there is, and no package has more layers than are drawn.
    #[test]
    fn plans_say_only_what_can_be_drawn() {
        for (name, p) in all() {
            assert!(p.legs.len() >= 5, "{name}: {} steps", p.legs.len());
            assert!(
                p.legs
                    .iter()
                    .all(|l| l.load.1.len() <= 6 && l.wires.iter().all(|w| *w < p.wires.len())),
                "{name}"
            );
        }
    }
}
