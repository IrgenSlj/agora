//! The agora command.
#![forbid(unsafe_code)]

mod config;

use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::serde_json::{Value, json};
use agora_model::{Fact, NodeId, Vocab, now_rfc3339};
use agora_source::{RepoConfig, Source};
use agora_term::{ScanSummary, Style};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: agora [--plain] [--ascii] [--width N] [command]

commands:
  (none)           the home screen
  status [--json]  branch, changes and crates per repository
  map [--json]     the stack: every crate by layer and repository
  show [--json] <crate>...
                   one card per crate: kind, layer, uses, used by
  help             this text
  --version        the version

An unknown command runs `agora-<command>` from PATH, if there is one.";

struct Args {
    command: Option<String>,
    rest: Vec<OsString>,
    names: Vec<String>,
    json: bool,
    plain: bool,
    ascii: bool,
    width: Option<usize>,
    version: bool,
}

/// Why the command line could not be used.
enum Failure {
    Usage(String),
    Error(String),
}

fn parse(args: Vec<OsString>) -> Result<Args, Failure> {
    use lexopt::prelude::*;
    let usage = |e: lexopt::Error| Failure::Usage(e.to_string());
    let mut a = Args {
        command: None,
        rest: Vec::new(),
        names: Vec::new(),
        json: false,
        plain: false,
        ascii: false,
        width: None,
        version: false,
    };
    let mut p = lexopt::Parser::from_args(args);
    while let Some(arg) = p.next().map_err(usage)? {
        match arg {
            Long("json") => a.json = true,
            Long("plain") => a.plain = true,
            Long("ascii") => a.ascii = true,
            Long("version") | Short('V') => a.version = true,
            Long("help") | Short('h') => a.command = Some("help".into()),
            Long("width") => {
                let w: usize = p
                    .value()
                    .map_err(usage)?
                    .parse()
                    .map_err(|_| Failure::Usage("--width needs a number".into()))?;
                a.width = Some(w);
            }
            Value(v) if a.command.as_deref() == Some("show") => {
                a.names.push(v.string().map_err(usage)?);
            }
            Value(v) if a.command.is_none() => {
                let v = v.string().map_err(usage)?;
                if !matches!(v.as_str(), "status" | "map" | "show" | "help") {
                    a.rest = p.raw_args().map_err(usage)?.collect();
                }
                a.command = Some(v);
            }
            _ => return Err(Failure::Usage(arg.unexpected().to_string())),
        }
    }
    Ok(a)
}

/// Scans every repository in parallel, all sources per repository.
fn scan(repos: &[RepoConfig]) -> Vec<Fact> {
    let sources = agora_source::builtin();
    std::thread::scope(|s| {
        let handles: Vec<_> = repos
            .iter()
            .map(|repo| {
                let sources = &sources;
                s.spawn(move || scan_repo(sources, repo))
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a scan thread does not panic"))
            .collect()
    })
}

fn scan_repo(sources: &[Box<dyn Source + Send + Sync>], repo: &RepoConfig) -> Vec<Fact> {
    let mut facts = Vec::new();
    for source in sources {
        match source.scan(repo) {
            Ok(f) => facts.extend(f),
            Err(e) => facts.push(Fact::new(
                &format!("repo:{}", repo.name),
                &format!("{}.error", source.name()),
                json!(e.to_string()),
                source.name(),
                &now_rfc3339(),
            )),
        }
    }
    facts
}

fn status_json(graph: &Graph) -> Value {
    let repos: Vec<Value> = graph
        .repos()
        .iter()
        .map(|r| {
            let crates = graph.crates_in(&r.name);
            let get = |k: &str| r.attrs.get(k).cloned().unwrap_or(Value::Null);
            json!({
                "name": r.name,
                "branch": get("git.branch"),
                "head": get("git.head"),
                "changes": get("git.changes"),
                "unpushed": get("git.unpushed"),
                "last_commit": get("git.last_commit"),
                "crates": crates.len(),
                "labelled": crates.iter().filter(|c| c.layer.is_some()).count(),
                "described": crates.iter().filter(|c| c.description.is_some()).count(),
                "missing": r.attrs.get("repo.missing") == Some(&json!(true)),
            })
        })
        .collect();
    json!({ "v": 1, "repos": repos })
}

fn map_json(graph: &Graph) -> Value {
    let nodes: Vec<Value> = graph
        .nodes()
        .iter()
        .map(|n| {
            json!({
                "id": n.id, "kind": n.kind, "name": n.name, "repo": n.repo,
                "layer": n.layer, "description": n.description,
            })
        })
        .collect();
    let violations: Vec<Value> = graph
        .layer_violations()
        .into_iter()
        .map(|(a, b)| json!({ "from": a, "to": b }))
        .collect();
    json!({ "v": 1, "nodes": nodes, "edges": graph.edges(), "violations": violations })
}

/// Runs `agora-<name>` from PATH and returns its exit code, if it exists.
fn external(name: &str, args: &[OsString]) -> Option<ExitCode> {
    // Only plain names, so a command can never point outside PATH.
    let plain = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !plain {
        return None;
    }
    let program = format!("agora-{name}{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::var_os("PATH")?;
    let found = std::env::split_paths(&path)
        .map(|d| d.join(&program))
        .find(|p| is_executable(p))?;
    let status = Command::new(found).args(args).status().ok()?;
    Some(ExitCode::from(status.code().map_or(1, |c| c as u8)))
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(p: &Path) -> bool {
    p.is_file()
}

fn run() -> Result<ExitCode, Failure> {
    let args = parse(std::env::args_os().skip(1).collect())?;
    if args.version {
        println!("agora {}", env!("CARGO_PKG_VERSION"));
        return Ok(ExitCode::SUCCESS);
    }
    let command = args.command.as_deref();
    if command == Some("help") {
        println!("{USAGE}");
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(name) = command.filter(|c| !matches!(*c, "status" | "map" | "show")) {
        return match external(name, &args.rest) {
            Some(code) => Ok(code),
            None => Err(Failure::Usage(format!("unknown command: {name}"))),
        };
    }
    if command == Some("show") && args.names.is_empty() {
        return Err(Failure::Usage("show needs at least one crate name".into()));
    }

    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let config_path = std::env::var_os("AGORA_CONFIG")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".config/agora/config.json")));
    let cwd = std::env::current_dir().map_err(|e| Failure::Error(e.to_string()))?;
    let repos =
        config::load(config_path.as_deref(), home.as_deref(), &cwd).map_err(Failure::Error)?;

    let started = Instant::now();
    let facts = scan(&repos);
    let millis = started.elapsed().as_millis();
    let roots: Vec<(String, PathBuf)> = repos
        .iter()
        .map(|r| (r.name.clone(), r.path.clone()))
        .collect();
    let graph = Graph::from_facts(&facts, &roots);

    let env_set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    let plain = args.plain
        || args.ascii
        || env_set("NO_COLOR")
        || std::env::var("TERM").is_ok_and(|t| t == "dumb");
    let width = args
        .width
        .or_else(|| std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()))
        .unwrap_or(120);
    let style = Style {
        colour: !plain,
        ascii: args.ascii,
        width,
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let shown = if command == Some("show") {
        find_shown(&graph, &args.names)?
    } else {
        Vec::new()
    };
    let out = match command {
        Some("show") if args.json => agora_term::render_parts_json(&graph, &shown),
        Some("show") => agora_term::render_parts(&graph, &shown, &Vocab::builtin(), &style),
        Some("status") if args.json => pretty(&status_json(&graph)),
        Some("status") => agora_term::render_status(&graph, now, &style),
        Some("map") if args.json => pretty(&map_json(&graph)),
        Some("map") => {
            let layout = StackLayout::build(&graph);
            agora_term::render_map(&graph, &layout, &Vocab::builtin(), &style)
        }
        _ => agora_term::render_home(
            &graph,
            &ScanSummary {
                millis,
                now,
                version: env!("CARGO_PKG_VERSION"),
            },
            &style,
        ),
    };
    print!("{out}");
    Ok(ExitCode::SUCCESS)
}

/// The crates the names point at, or an error that names the ones not found.
fn find_shown(graph: &Graph, names: &[String]) -> Result<Vec<NodeId>, Failure> {
    let mut ids: Vec<NodeId> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for name in names {
        let found = agora_term::find_parts(graph, name);
        if found.is_empty() {
            let mut msg = format!("no crate named {name}");
            let near = agora_term::near_names(graph, name);
            if !near.is_empty() {
                msg.push_str(&format!("\nclose names: {}", near.join(", ")));
            }
            unknown.push(msg);
        }
        for n in found {
            if !ids.contains(&n.id) {
                ids.push(n.id.clone());
            }
        }
    }
    if unknown.is_empty() {
        Ok(ids)
    } else {
        Err(Failure::Error(unknown.join("\n")))
    }
}

fn pretty(v: &Value) -> String {
    let mut s = agora_model::serde_json::to_string_pretty(v).expect("a JSON value serialises");
    s.push('\n');
    s
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(Failure::Usage(m)) => {
            eprintln!("agora: {m}\n\n{USAGE}");
            ExitCode::from(2)
        }
        Err(Failure::Error(m)) => {
            eprintln!("agora: {m}");
            ExitCode::from(1)
        }
    }
}
