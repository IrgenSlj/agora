//! `agora touched`: the tests and goldens a change touched, against a base commit.
//!
//! A test or golden that a change edits or removes is one whose contract moved; the
//! owner reads this list before trusting a green run. New ones are not listed.

use crate::cli::Args;
use crate::{Failure, Outcome, Setup, check_cmd, write_out};
use agora_source::touched::{Touch, What, touched};
use std::process::ExitCode;

/// The base when none is given: the working tree against the last commit.
const HEAD: &str = "HEAD";

pub(crate) fn run(args: &Args, s: &Setup) -> Outcome {
    let known: Vec<String> = s.config.repos.iter().map(|r| r.name.clone()).collect();
    if let Some(m) = check_cmd::unknown_repos(&args.names, &known) {
        return Err(Failure::Usage(m));
    }
    let base = args.base.as_deref().unwrap_or(HEAD);
    let mut text = String::new();
    let mut failed = false;
    for repo in &s.config.repos {
        if !args.names.is_empty() && !args.names.contains(&repo.name) {
            continue;
        }
        match touched(&repo.path, base) {
            Ok(found) => text.push_str(&render(&repo.name, base, &found)),
            Err(e) => {
                eprintln!("agora: {}: {e}", repo.name);
                failed = true;
            }
        }
    }
    write_out(&text).map_err(Failure::Error)?;
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// One heading per repository, then a row per touch: what happened, what it is, where.
fn render(repo: &str, base: &str, found: &[Touch]) -> String {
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
            render("agora", "HEAD", &found),
            "touched since HEAD in agora: 1 test, 1 helper, 2 goldens\n\
             \x20 edited   test    src/lib.rs               tests::waits\n\
             \x20 removed  helper  src/lib.rs               tests::setup\n\
             \x20 edited   golden  tests/golden/status.txt\n\
             \x20 edited   golden  tests/golden/map.txt\n"
        );
        assert_eq!(
            render("june", "main~3", &[]),
            "touched since main~3 in june: nothing\n"
        );
    }
}
