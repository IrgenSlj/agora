//! Session spend on the map: the reads and edits agents made in each crate's files.
//!
//! Worked out on each run from granted session records, for private views only. The facts
//! made here go into the graph a view draws, never into the log or the catalogue.

use agora_model::{Fact, Value};
use agora_source::sessions::Touch;
use std::collections::{BTreeMap, BTreeSet};

/// Where spend facts come from.
const SOURCE: &str = "sessions";

/// A crate on the map, for the sums.
pub struct Folder<'a> {
    /// Its repository.
    pub repo: &'a str,
    /// Its id on the map.
    pub id: &'a str,
    /// Its folder, written from the repository's root.
    pub dir: &'a str,
}

/// Reads, edits and sessions per crate, as facts on every crate given; a crate no
/// session touched gets zeros. A file belongs to the crate whose folder holds it, the
/// deepest; a file in no crate's folder counts for none.
pub fn facts(crates: &[Folder], touches: &[Touch], at: &str) -> Vec<Fact> {
    #[derive(Default)]
    struct Sum<'a> {
        reads: u64,
        edits: u64,
        sessions: BTreeSet<&'a str>,
    }
    let mut sums: BTreeMap<&str, Sum<'_>> = BTreeMap::new();
    let mut dirs: BTreeMap<&str, Vec<(&str, Vec<&str>)>> = BTreeMap::new();
    for c in crates {
        let parts = c.dir.split('/').filter(|p| !p.is_empty() && *p != ".");
        dirs.entry(c.repo)
            .or_default()
            .push((c.id, parts.collect()));
        sums.entry(c.id).or_default();
    }
    for t in touches {
        let path: Vec<&str> = t.path.split('/').collect();
        let owner = dirs
            .get(t.repo.as_str())
            .into_iter()
            .flatten()
            .filter(|(_, parts)| path.len() > parts.len() && path.starts_with(parts))
            .max_by_key(|(_, parts)| parts.len());
        let Some((id, _)) = owner else { continue };
        let sum = sums.entry(id).or_default();
        sum.reads += t.reads;
        sum.edits += t.edits;
        sum.sessions.insert(&t.session);
    }
    sums.into_iter()
        .flat_map(|(id, s)| {
            [
                ("spend.reads", s.reads),
                ("spend.edits", s.edits),
                ("spend.sessions", s.sessions.len() as u64),
            ]
            .map(|(key, n)| {
                Fact::new(
                    id,
                    key,
                    Value::from(u32::try_from(n).unwrap_or(u32::MAX)),
                    SOURCE,
                    at,
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CRATES: [Folder; 3] = [
        Folder {
            repo: "app",
            id: "crate:app/app",
            dir: ".",
        },
        Folder {
            repo: "app",
            id: "crate:app/core",
            dir: "crates/core",
        },
        Folder {
            repo: "app",
            id: "crate:app/quiet",
            dir: "crates/quiet",
        },
    ];

    fn touch(session: &str, repo: &str, path: &str, reads: u64, edits: u64) -> Touch {
        Touch {
            session: session.into(),
            repo: repo.into(),
            path: path.into(),
            reads,
            edits,
        }
    }

    fn get(facts: &[Fact], subject: &str, key: &str) -> u64 {
        facts
            .iter()
            .find(|f| f.subject == subject && f.key == key)
            .and_then(|f| f.value.as_u64())
            .unwrap_or_else(|| panic!("{subject} {key}"))
    }

    #[test]
    fn the_deepest_crate_folder_owns_a_file() {
        let touches = [
            touch("s1", "app", "crates/core/src/lib.rs", 3, 1),
            touch("s2", "app", "crates/core/src/x.rs", 1, 0),
            touch("s1", "app", "src/main.rs", 2, 2),
            touch("s1", "app", "README.md", 1, 0),
            touch("s1", "other", "crates/core/src/lib.rs", 9, 9),
        ];
        let f = facts(&CRATES, &touches, "t");
        assert_eq!(get(&f, "crate:app/core", "spend.reads"), 4);
        assert_eq!(get(&f, "crate:app/core", "spend.edits"), 1);
        assert_eq!(get(&f, "crate:app/core", "spend.sessions"), 2);
        assert_eq!(get(&f, "crate:app/app", "spend.reads"), 3);
        assert_eq!(get(&f, "crate:app/app", "spend.sessions"), 1);
        assert_eq!(get(&f, "crate:app/quiet", "spend.reads"), 0);
        assert_eq!(get(&f, "crate:app/quiet", "spend.sessions"), 0);
    }

    #[test]
    fn a_folder_with_a_crate_name_prefix_is_not_the_crate() {
        let touches = [touch("s1", "app", "crates/core-old/lib.rs", 5, 0)];
        let f = facts(&CRATES, &touches, "t");
        assert_eq!(get(&f, "crate:app/core", "spend.reads"), 0);
        assert_eq!(get(&f, "crate:app/app", "spend.reads"), 5);
    }
}
