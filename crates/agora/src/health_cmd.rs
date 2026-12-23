//! `agora health [--json] [--full] [REPO...]`: what a careful reviewer looks at first.
//! `agora-source` reads the tracked files, `agora-work` holds the rules, `agora-term` the text.

use crate::{Failure, Outcome, Setup, check_cmd, cli::Args, write_out};
use agora_model::agora_json::{self, Object};
use agora_model::{Fact, Value, json};
use agora_source::RepoConfig;
use agora_term::render_health;
use agora_work::health::{Health, Place, assess};
use std::process::ExitCode;

pub(crate) fn run(args: &Args, s: &Setup) -> Outcome {
    let known: Vec<String> = s.config.repos.iter().map(|r| r.name.clone()).collect();
    if let Some(m) = check_cmd::unknown_repos(&args.names, &known) {
        return Err(Failure::Usage(m));
    }
    let asked = |r: &&RepoConfig| args.names.is_empty() || args.names.contains(&r.name);
    let repos: Vec<&RepoConfig> = s.config.repos.iter().filter(asked).collect();
    let mut all = Vec::new();
    let mut failed = false;
    for (repo, answer) in answers(&repos) {
        match answer {
            Ok(health) => all.push((repo, health)),
            Err(e) => {
                eprintln!("agora: {repo}: {e}");
                failed = true;
            }
        }
    }
    write_out(&if args.json {
        render_json(&all)
    } else {
        render_health(&all, args.brief.full)
    })
    .map_err(Failure::Error)?;
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// Each repository's page or why it has none, read side by side.
fn answers(repos: &[&RepoConfig]) -> Vec<(String, Result<Health, String>)> {
    std::thread::scope(|scope| {
        let read = |repo: &RepoConfig| {
            let tree = agora_source::health::read(&repo.path).map_err(|e| e.to_string())?;
            Ok(assess(&tree))
        };
        let running: Vec<_> = repos
            .iter()
            .map(|repo| (repo.name.clone(), scope.spawn(move || read(repo))))
            .collect();
        let done = running.into_iter();
        done.map(|(name, thread)| (name, thread.join().expect("the rules do not panic")))
            .collect()
    })
}

/// The counts as facts for a private log entry, `health.RULE` on the repository. One that cannot
/// be read says so in the scan already, and has none.
pub(crate) fn facts(repos: &[RepoConfig], at: &str) -> Vec<Fact> {
    let mut out = Vec::new();
    for (repo, answer) in answers(&repos.iter().collect::<Vec<_>>()) {
        for line in answer.iter().flat_map(|health| &health.lines) {
            let key = format!("health.{}", line.rule);
            let count = json!(line.places.len().to_string());
            out.push(Fact::new(
                &format!("repo:{repo}"),
                &key,
                count,
                "health",
                at,
            ));
        }
    }
    out
}

fn place_json(p: &Place) -> Value {
    Value::Object(
        Object::new()
            .with("path", &p.path)
            .with("line", u64::from(p.line))
            .with("what", &p.what),
    )
}

fn render_json(all: &[(String, Health)]) -> String {
    let repo = |(name, health): &(String, Health)| {
        let lines = health.lines.iter().map(|line| {
            let places: Vec<Value> = line.places.iter().map(place_json).collect();
            Value::Object(Object::new().with("rule", line.rule).with("places", places))
        });
        let tests = Object::new()
            .with("beside", health.tests.beside)
            .with("own_file", health.tests.own_file)
            .with("folder", health.tests.folder);
        Value::Object(
            Object::new()
                .with("name", name)
                .with("tests", Value::Object(tests))
                .with("rules", lines.collect::<Vec<_>>()),
        )
    };
    let repos: Vec<Value> = all.iter().map(repo).collect();
    let value = Value::Object(Object::new().with("v", 1u8).with("repos", repos));
    agora_json::to_string_pretty(&value) + "\n"
}
