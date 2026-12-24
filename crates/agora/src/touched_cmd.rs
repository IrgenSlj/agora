//! `agora touched`: the tests and goldens a change touched, against a base commit.
//!
//! A test or golden that a change edits or removes is one whose contract moved; the
//! owner reads this list before trusting a green run. New ones are not listed.

use crate::cli::Args;
use crate::{Failure, Outcome, Setup, check_cmd, write_out};
use agora_source::touched::touched;
use agora_term::render_touched;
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
            Ok(found) => text.push_str(&render_touched(&repo.name, base, &found)),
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
