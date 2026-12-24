//! `agora health [--json] [--full] [REPO...]`: what a careful reviewer looks at first.
//! `agora-source` reads the tracked files, `agora-work` holds the rules, `agora-term` the text.

use crate::{Failure, Outcome, Setup, check_cmd, cli::Args, now, write_out};
use agora_model::agora_json::{self, Object};
use agora_model::{Fact, Value, json};
use agora_source::RepoConfig;
use agora_term::{Ci, HealthPage, render_health};
use agora_work::health::{Health, Place, assess};
use agora_work::measured::{self, Measured};
use agora_work::runs::{Last, last_runs};
use std::process::ExitCode;

pub(crate) fn run(args: &Args, s: &Setup) -> Outcome {
    let known: Vec<String> = s.config.repos.iter().map(|r| r.name.clone()).collect();
    if let Some(m) = check_cmd::unknown_repos(&args.names, &known) {
        return Err(Failure::Usage(m));
    }
    let asked = |r: &&RepoConfig| args.names.is_empty() || args.names.contains(&r.name);
    let repos: Vec<&RepoConfig> = s.config.repos.iter().filter(asked).collect();
    let now = now();
    let mut all = Vec::new();
    let mut failed = false;
    // The pages are read here and CI over the network, for a second or two, so at once.
    let (pages, runs) = std::thread::scope(|scope| {
        let runs = scope.spawn(|| last_ci(&repos, now));
        let pages = answers(&repos);
        (pages, runs.join().expect("a read does not panic"))
    });
    for (((repo, answer), ci), place) in pages.into_iter().zip(runs).zip(&repos) {
        let saved = agora_source::measured::read(&place.path);
        let measured = saved.map(|files| measured::last(&files));
        let measured = measured.map_err(|e| e.to_string());
        failed |= ci.is_err() || measured.is_err();
        match answer {
            Ok(health) => all.push(HealthPage {
                repo,
                health,
                ci,
                measured,
            }),
            Err(e) => {
                eprintln!("agora: {repo}: {e}");
                failed = true;
            }
        }
    }
    write_out(&if args.json {
        render_json(&all)
    } else {
        render_health(&all, args.brief.full, now)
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

/// What each repository's last CI runs said, read side by side.
fn last_ci(repos: &[&RepoConfig], now: u64) -> Vec<Ci> {
    std::thread::scope(|scope| {
        let read = |repo: &RepoConfig| {
            let runs = agora_source::ci::latest(&repo.path).map_err(|e| e.to_string())?;
            Ok(runs.map(|runs| last_runs(&runs, now)))
        };
        let asked: Vec<_> = repos
            .iter()
            .map(|repo| scope.spawn(move || read(repo)))
            .collect();
        let done = asked.into_iter();
        done.map(|thread| thread.join().expect("a read does not panic"))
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

/// The runs, null with no address on GitHub, or an object with the `error` that hid them.
fn ci_json(ci: &Ci) -> Value {
    let run = |last: &Last| {
        let run = Object::new()
            .with("workflow", &last.workflow)
            .with("event", &last.event)
            .with("run", last.id)
            .with("at", agora_model::rfc3339(last.at))
            .with("red_in_a_row", last.red)
            .with("last_green", last.green.map(agora_model::rfc3339));
        Value::Object(run)
    };
    match ci {
        Ok(None) => Value::Null,
        Ok(Some(last)) => last.iter().map(run).collect::<Vec<_>>().into(),
        Err(e) => Value::Object(Object::new().with("error", e)),
    }
}

/// The last measurement, null when there is none, or an object with the `error` that hid it.
fn measured_json(last: &Result<Option<Measured>, String>) -> Value {
    let last = match last {
        Ok(None) => return Value::Null,
        Err(e) => return Value::Object(Object::new().with("error", e)),
        Ok(Some(last)) => last,
    };
    let slow = last.slowest.iter().map(|(ms, name)| {
        let test = Object::new().with("ms", *ms).with("name", name);
        Value::Object(test)
    });
    let rebuild = last.rebuild.as_ref();
    let out = Object::new()
        .with("path", &last.path)
        .with("at", agora_model::rfc3339(last.at))
        .with("commit", &last.commit)
        .with("load_percent", last.load_percent)
        .with("clean_build_ms", last.clean_build_ms)
        .with("clean_target_mb", last.clean_target_mb)
        .with("rebuild_ms", rebuild.map(|(ms, _)| *ms))
        .with("edited", rebuild.map(|(_, file)| file.clone()))
        .with("tests_ms", last.tests_ms)
        .with("failed", last.failed)
        .with("slowest", slow.collect::<Vec<_>>());
    Value::Object(out)
}

fn render_json(all: &[HealthPage]) -> String {
    let repo = |page: &HealthPage| {
        let health = &page.health;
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
                .with("name", &page.repo)
                .with("tests", Value::Object(tests))
                .with("rules", lines.collect::<Vec<_>>())
                .with("ci", ci_json(&page.ci))
                .with("measured", measured_json(&page.measured)),
        )
    };
    let repos: Vec<Value> = all.iter().map(repo).collect();
    let value = Value::Object(Object::new().with("v", 1u8).with("repos", repos));
    agora_json::to_string_pretty(&value) + "\n"
}
