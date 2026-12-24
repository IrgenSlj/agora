//! What the last measurement of a repository says, for `agora health`: how long a clean build,
//! the build after one edit and the tests take, and which tests are slowest.

use agora_source::health::Page;

/// Older numbers say little of today's code.
const OLD: u64 = 14 * 86_400;

/// One saved result of `scripts/measure.sh`. A number it does not hold is `None`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    /// The file it came from, from the repository's root.
    pub path: String,
    /// When it was measured, in seconds since 1970.
    pub at: u64,
    /// The commit it was measured at.
    pub commit: String,
    /// Work waiting for a core at the start, in percent of the cores.
    pub load_percent: Option<u64>,
    /// A build of everything from nothing.
    pub clean_build_ms: Option<u64>,
    /// The size of that build.
    pub clean_target_mb: Option<u64>,
    /// The build after one edit, and the file edited.
    pub rebuild: Option<(u64, String)>,
    /// All tests, already built: the faster of the runs.
    pub tests_ms: Option<u64>,
    /// How many tests failed in the last run.
    pub failed: Option<u64>,
    /// The slowest tests, slowest first.
    pub slowest: Vec<(u64, String)>,
}

impl Measured {
    /// Other work ran beside it, so its times are too long.
    pub fn busy(&self) -> bool {
        self.load_percent.is_some_and(|load| load > 100)
    }

    /// More than two weeks old at `now`.
    pub fn old(&self, now: u64) -> bool {
        self.at + OLD < now
    }
}

/// The newest of the saved results; a file without a time is not one.
pub fn last(files: &[Page]) -> Option<Measured> {
    files.iter().filter_map(parse).max_by_key(|m| m.at)
}

/// Reads `key value` lines and passes over the ones it does not know.
fn parse(file: &Page) -> Option<Measured> {
    let mut out = Measured {
        path: file.path.clone(),
        ..Measured::default()
    };
    let mut at = None;
    for line in file.text.lines() {
        let Some((key, value)) = line.split_once(' ') else {
            continue;
        };
        let (first, rest) = value.split_once(' ').unwrap_or((value, ""));
        let number = first.parse().ok();
        match key {
            "at" => at = agora_model::seconds(value),
            "commit" => out.commit = value.into(),
            "load_percent" => out.load_percent = number,
            "clean_build_ms" => out.clean_build_ms = number,
            "clean_target_mb" => out.clean_target_mb = number,
            "rebuild_ms" => out.rebuild = number.map(|ms| (ms, rest.into())),
            "tests_ms" => out.tests_ms = out.tests_ms.into_iter().chain(number).min(),
            "failed" => out.failed = number,
            "slow_test_ms" => out.slowest.extend(number.map(|ms| (ms, rest.into()))),
            _ => {}
        }
    }
    out.at = at?;
    out.slowest.sort_by_key(|(ms, _)| std::cmp::Reverse(*ms));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(path: &str, text: &str) -> Page {
        Page {
            path: path.into(),
            text: text.into(),
        }
    }

    #[test]
    fn the_newest_result_counts_and_a_number_it_lacks_stays_open() {
        let files = [
            page(
                "a.txt",
                "at 1970-01-02T00:00:00Z\ncommit abc\ntests_ms 900\ntests_ms 800\nodd\nnew 1\nrebuild_ms 70 src/a b.rs\nslow_test_ms 5 x\nslow_test_ms 9 y z\nfailed x\n",
            ),
            page("b.txt", "at 1970-01-01T00:00:00Z\ntests_ms 1\n"),
            page("notes.txt", "tests_ms 2\n"),
        ];
        let got = last(&files).expect("a result");
        assert_eq!((&*got.path, got.at, &*got.commit), ("a.txt", 86_400, "abc"));
        assert_eq!(
            (got.tests_ms, got.failed, got.clean_build_ms),
            (Some(800), None, None)
        );
        assert_eq!(got.rebuild, Some((70, "src/a b.rs".into())));
        assert_eq!(got.slowest, [(9, "y z".into()), (5, "x".into())]);
        assert!(!got.old(86_400 + OLD));
        assert!(got.old(86_401 + OLD));
        assert_eq!(last(&files[2..]), None);
    }
}
