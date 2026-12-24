//! The `agora touched` text.

use agora_source::touched::{Touch, What};

/// One heading per repository, then a row per touch: what happened, what it is, where.
pub fn render_touched(repo: &str, base: &str, found: &[Touch]) -> String {
    let counts: Vec<String> = [What::Test, What::Helper, What::Golden]
        .into_iter()
        .filter_map(|what| {
            let n = found.iter().filter(|t| t.what == what).count();
            let s = if n == 1 { "" } else { "s" };
            (n > 0).then(|| format!("{n} {}{s}", word(what)))
        })
        .collect();
    let counts = if counts.is_empty() {
        "nothing".to_string()
    } else {
        counts.join(", ")
    };
    let mut out = format!("touched since {base} in {repo}: {counts}\n");
    let wide = found.iter().map(|t| t.path.len()).max().unwrap_or(0);
    for t in found {
        let done = if t.removed { "removed" } else { "edited" };
        let row = format!(
            "  {done:<7}  {:<6}  {:<wide$}  {}",
            word(t.what),
            t.path,
            t.name
        );
        out.push_str(row.trim_end());
        out.push('\n');
    }
    out
}

fn word(what: What) -> &'static str {
    match what {
        What::Test => "test",
        What::Helper => "helper",
        What::Golden => "golden",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(what: What, path: &str, name: &str, removed: bool) -> Touch {
        Touch {
            what,
            path: path.into(),
            name: name.into(),
            removed,
        }
    }

    #[test]
    fn a_row_per_touch_under_a_count_and_one_line_when_nothing() {
        let found = [
            touch(What::Test, "src/lib.rs", "tests::waits", false),
            touch(What::Helper, "src/lib.rs", "tests::setup", true),
            touch(What::Golden, "tests/golden/status.txt", "", false),
            touch(What::Golden, "tests/golden/map.txt", "", false),
        ];
        assert_eq!(
            render_touched("agora", "HEAD", &found),
            "touched since HEAD in agora: 1 test, 1 helper, 2 goldens\n\
             \x20 edited   test    src/lib.rs               tests::waits\n\
             \x20 removed  helper  src/lib.rs               tests::setup\n\
             \x20 edited   golden  tests/golden/status.txt\n\
             \x20 edited   golden  tests/golden/map.txt\n"
        );
        assert_eq!(
            render_touched("june", "main~3", &[]),
            "touched since main~3 in june: nothing\n"
        );
    }
}
