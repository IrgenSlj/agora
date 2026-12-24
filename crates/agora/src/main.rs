//! The agora command.
#![forbid(unsafe_code)]

mod brief;
mod catalogue_cmd;
mod check_cmd;
mod cli;
mod config;
mod draft_cmd;
mod draft_view;
mod draw_cmd;
mod dupes_cmd;
mod find_cmd;
mod formats;
mod health_cmd;
mod impact_cmd;
mod log_cmd;
mod practice;
mod privacy;
mod scan;
mod sessions_cmd;
mod speed_cmd;
mod spend;
mod stale;
mod sweep_cmd;
mod touched_cmd;

use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::agora_json::{self, Object, ToJson};
use agora_model::{Fact, NodeId, Value, Vocab, json, now_rfc3339};
use agora_term::{ScanSummary, Style};
use cli::{Args, Command, Conflict, Flag, Words};
use scan::{Problem, Scan, require_complete};
use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const USAGE: &str = "usage: agora [--plain] [--ascii] [--width N] [command]

commands:
  (none)           the home screen
  status [--json]  branch, changes and crates per repository
  map [--json] [--matrix]
                   the stack: every crate by layer and repository;
                   --matrix draws who uses whom, crates in layer order on
                   both axes, a use that points up a layer above the diagonal
  show [--json] [--spend] <crate>...
                   one card per crate: kind, layer, uses, used by
  impact [--json] REPO/CRATE
                   who depends on a crate and which packages to test
  practice [--json] [REPO...]
                   build, test and session habits in the selected repositories
  health [--json] [--full] [REPO...]
                   what to look at first: checks release builds skip, long
                   functions, unused public items, broken links and more
  sweep RULE [REPO...]
                   print private instructions for repositories that need a fix
  draw [--local | --public] [--spend] [--slides | --cube [--view SPEC] | --tabs] [-o FILE]
                   the stack and a card for every crate, as one HTML page;
                   --local is the private default, --public shares structure only;
                   --slides draws a 16:9 deck: the shape, a sheet per repository
                   and the longest chain of uses; --cube draws each crate as a block
                   on its layer's floor, one strip per repository; --view opens it
                   on a view spec (agora draft view), the rest faint; --tabs draws
                   the bar that opens stack.html, cube.html and slides.html
  --spend          with show or draw: the reads and edits agents made in
                   each crate, from granted session folders; never logged
  diff [--json] [--public]
                   scan, show what changed since the last entry, append one;
                   --public logs only what the catalogue may publish, in a
                   log of its own
  brief <repo> [--since N] [--through N] [--full] [--advance]
                   what changed since the saved position, else the last entry;
                   --advance saves the newest entry as the position
  log [--json] [--verify] [--public]
                   list the log entries; --verify checks the hash chain;
                   --public reads the public log
  log --adopt-legacy
                   copy verified private history into the active collection
  check [--json] [--policy house|home] [<repo>...]
                   run the checks; exit 1 when one fails
  catalogue [-o FILE]
                   the public crates as JSON; needs a repository marked public
  speed [<repo>...]
                   checks and CI per day for the last 7 days: the middle local
                   check from granted session folders, pushes the test
                   workflow passed or failed, CI minutes, the wait to green;
                   reads the network through gh
  touched [--base REV] [<repo>...]
                   the tests and goldens a change edits or removes, against
                   REV (default HEAD, the working tree against the last commit)
  dupes [--json] [--min N] [<repo>...]
                   code in more than one crate; --min is the fewest tokens
  find [--json] <word>...
                   public items whose name holds every word; exit 1 when none
  sessions [--json] [--allow FOLDER] [--waits]
                   what coding agents spent, one row per session; asks before
                   it reads a session folder named in the configuration
  --waits          inspect shell commands for waits on this run only
  sessions forget [FOLDER...]
                   take back the grant for a folder, or for all
  help             this text
  --version        the version

Colour is on at a terminal; CLICOLOR_FORCE=1 keeps it through a pipe;
NO_COLOR or --plain turns it off. --width, then COLUMNS, sets the width.
An unknown command runs `agora-<command>` from PATH, if there is one.";

/// Why the command line could not be used.
pub(crate) enum Failure {
    Usage(String),
    Error(String),
}

/// What a command returns: its exit code, or why it could not run.
type Outcome = Result<ExitCode, Failure>;

/// Which sources must have read every repository before a command may use the
/// scan. Otherwise a source that failed is a warning.
#[derive(Clone, Copy)]
enum Complete {
    Any,
    /// Every source that ran.
    All,
    Only(&'static [&'static str]),
    /// Read only these sources in the repositories named after any leading arguments.
    Selected {
        sources: &'static [&'static str],
        first_repo: usize,
    },
    /// The public scan, always complete; `--public` asks for it too.
    Public,
}

/// What a command reads before its function runs.
#[derive(Clone, Copy)]
enum Run {
    Now(fn(&Args) -> Outcome),
    /// The configuration and the log, with no scan; the function reads what else it needs.
    Config(fn(&Args, &Setup) -> Outcome),
    Scan(Complete, fn(&Args, &Setup, Scanned) -> Outcome),
}

/// Every command built in, in the order of the help: the flags it takes, the
/// words after it and what it reads. Any other name runs `agora-<name>` from
/// PATH. `draft` is hidden: it holds work in the develop gear. The nameless
/// row is the home view.
const COMMANDS: [Command<Run>; 21] = [
    Command::new(
        "brief",
        &[Flag::Since, Flag::Through, Flag::Full, Flag::Advance],
        Words::Any,
        Run::Config(brief),
    ),
    Command::new("status", &[Flag::Json], Words::No, scan(status)),
    Command::new("map", &[Flag::Json, Flag::Matrix], Words::No, scan(map)),
    Command::new(
        "show",
        &[Flag::Json, Flag::Spend],
        Words::Need("show needs at least one crate name"),
        scan(show),
    ),
    Command::new("impact", &[Flag::Json], Words::Any, scan(impact_cmd::run))
        .with_check(impact_cmd::check),
    Command::new(
        "practice",
        &[Flag::Json],
        Words::Repos,
        Run::Scan(
            Complete::Selected {
                sources: &["cargo"],
                first_repo: 0,
            },
            practice::run,
        ),
    ),
    Command::new(
        "health",
        &[Flag::Json, Flag::Full],
        Words::Any,
        Run::Config(health_cmd::run),
    ),
    Command::new(
        "sweep",
        &[],
        Words::Need("sweep needs a rule"),
        Run::Scan(
            Complete::Selected {
                sources: &["cargo"],
                first_repo: 1,
            },
            sweep_cmd::run,
        ),
    )
    .with_check(sweep_cmd::check),
    Command::new(
        "draw",
        &[
            Flag::Public,
            Flag::Local,
            Flag::Spend,
            Flag::Slides,
            Flag::Cube,
            Flag::Tabs,
            Flag::View,
            Flag::Output,
        ],
        Words::No,
        scan(draw_cmd::run),
    )
    .with_check(draw_cmd::check),
    Command::new(
        "diff",
        &[Flag::Json, Flag::Public],
        Words::No,
        Run::Scan(Complete::All, diff),
    ),
    Command::new(
        "log",
        &[Flag::Json, Flag::Verify, Flag::Public, Flag::AdoptLegacy],
        Words::No,
        Run::Config(log),
    ),
    Command::new(
        "check",
        &[Flag::Json, Flag::Policy],
        Words::Repos,
        Run::Scan(Complete::Only(&CHECK_SOURCES), check),
    ),
    Command::new(
        "catalogue",
        &[Flag::Json, Flag::Output],
        Words::No,
        Run::Scan(Complete::Public, catalogue),
    ),
    Command::new("speed", &[], Words::Repos, Run::Config(speed_cmd::run)),
    Command::new(
        "touched",
        &[Flag::Base],
        Words::Repos,
        Run::Config(touched_cmd::run),
    ),
    Command::new("dupes", &[Flag::Json, Flag::Min], Words::Repos, scan(dupes)),
    Command::new(
        "find",
        &[Flag::Json],
        Words::Need("find needs at least one word"),
        scan(find),
    ),
    Command::new(
        "sessions",
        &[Flag::Json, Flag::Waits, Flag::Allow],
        Words::Any,
        Run::Config(sessions),
    ),
    Command::new("help", &[], Words::Any, Run::Now(help)),
    Command::new(
        "draft",
        &[Flag::Tokens, Flag::Json],
        Words::Any,
        scan(draft_cmd::draft),
    )
    .with_check(draft_cmd::draft_check),
    Command::new("", &[], Words::No, scan(home)),
];

/// A command that scans and takes whatever the scan read.
const fn scan(run: fn(&Args, &Setup, Scanned) -> Outcome) -> Run {
    Run::Scan(Complete::Any, run)
}

const ADOPT: &str = "log --adopt-legacy is a private copy operation with text output";

const CONFLICTS: [Conflict; 10] = [
    (Flag::Slides, Flag::Cube, "choose either --slides or --cube"),
    (
        Flag::Tabs,
        Flag::Slides,
        "--tabs draws the bar alone; draw the deck on its own",
    ),
    (
        Flag::Tabs,
        Flag::Cube,
        "--tabs draws the bar alone; draw the cube on its own",
    ),
    (
        Flag::Matrix,
        Flag::Json,
        "--matrix has no JSON shape: map --json carries every use",
    ),
    (
        Flag::Local,
        Flag::Public,
        "choose either --local or --public",
    ),
    (
        Flag::Spend,
        Flag::Public,
        "--spend is private: it cannot go with --public",
    ),
    (Flag::AdoptLegacy, Flag::Public, ADOPT),
    (Flag::AdoptLegacy, Flag::Verify, ADOPT),
    (Flag::AdoptLegacy, Flag::Json, ADOPT),
    (
        Flag::Advance,
        Flag::Through,
        "--advance saves the newest entry, so it takes no --through",
    ),
];

/// The sources public output is made from.
const PUBLIC_SOURCES: [&str; 1] = ["remote"];
/// The sources the checks read.
const CHECK_SOURCES: [&str; 3] = ["cargo", "files", "remote"];

fn coverage(problems: &[Problem]) -> Value {
    let failures = problems
        .iter()
        .map(|p| {
            Value::Object(
                Object::new()
                    .with("repo", &p.repo)
                    .with("source", p.source.unwrap_or("root")),
            )
        })
        .collect::<Vec<_>>();
    Value::Object(
        Object::new()
            .with("complete", failures.is_empty())
            .with("failures", failures),
    )
}

fn status_json(graph: &Graph, problems: &[Problem]) -> Value {
    let repos: Vec<Value> = graph
        .repos()
        .iter()
        .map(|r| {
            let crates = graph.crates_in(&r.name);
            let get = |k: &str| r.attrs.get(k).cloned().unwrap_or(Value::Null);
            Value::Object(
                Object::new()
                    .with("name", &r.name)
                    .with(
                        "repository",
                        r.attrs
                            .get("config.repository")
                            .and_then(Value::as_str)
                            .unwrap_or(&r.name),
                    )
                    .with("revision", get("git.revision"))
                    .with("dirty", get("git.dirty"))
                    .with("branch", get("git.branch"))
                    .with("head", get("git.head"))
                    .with("changes", get("git.changes"))
                    .with("unpushed", get("git.unpushed"))
                    .with("last_commit", get("git.last_commit"))
                    .with("crates", crates.len())
                    .with(
                        "labelled",
                        crates.iter().filter(|c| c.layer.is_some()).count(),
                    )
                    .with(
                        "described",
                        crates.iter().filter(|c| c.description.is_some()).count(),
                    )
                    .with("missing", r.attrs.get("repo.missing") == Some(&json!(true))),
            )
        })
        .collect();
    Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("repos", repos)
            .with("coverage", coverage(problems))
            .with("stray_plates", stray_json(graph))
            .with("plate_conflicts", conflicts_json(graph)),
    )
}

fn map_json(graph: &Graph, problems: &[Problem]) -> Value {
    let nodes: Vec<Value> = graph
        .nodes()
        .iter()
        .map(|n| {
            Value::Object(
                Object::new()
                    .with("id", &n.id)
                    .with("kind", &n.kind)
                    .with("name", &n.name)
                    .with("repo", &n.repo)
                    .with("layer", n.layer)
                    .with("description", &n.description)
                    .with("items", agora_graph::library::items(n)),
            )
        })
        .collect();
    let violations: Vec<Value> = graph
        .layer_violations()
        .into_iter()
        .map(|(a, b)| Value::Object(Object::new().with("from", a).with("to", b)))
        .collect();
    let edges: Vec<Value> = graph.edges().iter().map(ToJson::to_json).collect();
    let unresolved_git = graph
        .unresolved_git_uses()
        .iter()
        .map(|gap| {
            let reason = match gap.candidates.len() {
                0 => "unmapped",
                1 => "package_missing",
                _ => "ambiguous",
            };
            Value::Object(
                Object::new()
                    .with("from", &gap.from)
                    .with("package", &gap.package)
                    .with("reason", reason)
                    .with("candidates", &gap.candidates),
            )
        })
        .collect::<Vec<_>>();
    Value::Object(
        Object::new()
            .with("v", 1u8)
            .with("nodes", nodes)
            .with("edges", edges)
            .with("unresolved_git", unresolved_git)
            .with("violations", violations)
            .with("coverage", coverage(problems))
            .with("stray_plates", stray_json(graph))
            .with("plate_conflicts", conflicts_json(graph)),
    )
}

fn stray_json(graph: &Graph) -> Vec<Value> {
    graph
        .stray_plates()
        .iter()
        .map(|id| Value::from(id.0.as_str()))
        .collect()
}

fn conflicts_json(graph: &Graph) -> Vec<Value> {
    graph
        .plate_conflicts()
        .into_iter()
        .map(|(id, own, plate)| {
            Value::Object(
                Object::new()
                    .with("id", id)
                    .with("crate_layer", own)
                    .with("config_layer", plate),
            )
        })
        .collect()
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
    let status = std::process::Command::new(found).args(args).status().ok()?;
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

/// Colour, glyphs and width from the flags and the environment.
fn style_of(args: &Args) -> Style {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let colour = wants_colour(
        args.plain || args.ascii,
        std::io::stdout().is_terminal(),
        env("NO_COLOR").is_some(),
        env("CLICOLOR_FORCE").is_some_and(|v| v != "0"),
        env("TERM").is_some_and(|t| t == "dumb"),
    );
    let width = args
        .width
        .or_else(|| env("COLUMNS").and_then(|c| c.parse().ok()))
        .unwrap_or(120);
    Style {
        colour,
        truecolor: full_colour(env("COLORTERM").as_deref()),
        ascii: args.ascii,
        width,
    }
}

/// Whether the terminal says it takes 24-bit colour, as `COLORTERM` does by convention.
fn full_colour(colorterm: Option<&str>) -> bool {
    matches!(colorterm, Some("truecolor" | "24bit"))
}

/// Colour on a terminal, or through a pipe when `CLICOLOR_FORCE` asks. A flag,
/// `NO_COLOR` or a dumb terminal turns it off whatever else is set.
fn wants_colour(flag_off: bool, terminal: bool, no_colour: bool, force: bool, dumb: bool) -> bool {
    !flag_off && !no_colour && !dumb && (terminal || force)
}

fn run() -> Outcome {
    let mut args = cli::parse(std::env::args_os().skip(1).collect(), &COMMANDS, &CONFLICTS)?;
    if args.version {
        return print(&format!("agora {}\n", env!("CARGO_PKG_VERSION")));
    }
    let alias = draft_cmd::promoted(&mut args);
    let name = alias.as_deref().or(args.command.as_deref());
    let Some(command) = cli::lookup(&COMMANDS, name) else {
        let name = args.command.as_deref().unwrap_or_default();
        return external(name, &args.rest)
            .ok_or_else(|| Failure::Usage(format!("unknown command: {name}")));
    };
    match command.run {
        Run::Now(run) => run(&args),
        Run::Config(run) => run(&args, &setup(&args)?),
        Run::Scan(complete, run) => {
            let setup = setup(&args)?;
            let scanned = scan_for(&args, &setup, command.words, complete)?;
            run(&args, &setup, scanned)
        }
    }
}

/// What every command that reads the configuration starts from.
struct Setup {
    home: Option<PathBuf>,
    config: config::Config,
    history: log_cmd::History,
    style: Style,
}

fn setup(args: &Args) -> Result<Setup, Failure> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let config_path = std::env::var_os("AGORA_CONFIG").map(PathBuf::from);
    let cwd = std::env::current_dir().map_err(|e| Failure::Error(e.to_string()))?;
    let config =
        config::load(config_path.as_deref(), home.as_deref(), &cwd).map_err(Failure::Error)?;
    let history = log_cmd::History {
        collection: config.collection.clone(),
        project: config.unconfigured.then(|| config.repos[0].path.clone()),
    };
    Ok(Setup {
        home,
        config,
        history,
        style: style_of(args),
    })
}

/// The repositories a command read, and the graph made from them.
struct Scanned {
    repos: Vec<agora_source::RepoConfig>,
    facts: Vec<Fact>,
    problems: Vec<Problem>,
    graph: Graph,
    roots: Vec<(String, PathBuf)>,
    millis: u128,
}

/// Scans for a command. Public output reads only the public repositories, and
/// only once they pass the privacy checks.
fn scan_for(args: &Args, s: &Setup, words: Words, complete: Complete) -> Result<Scanned, Failure> {
    let config = &s.config;
    let public = args.public || matches!(complete, Complete::Public);
    if public && config.public.is_empty() {
        return Err(Failure::Error(catalogue_cmd::NO_PUBLIC.into()));
    }
    let selected = match complete {
        Complete::Selected { first_repo, .. } => Some(&args.names[first_repo..]),
        _ => None,
    };
    if selected.is_some() || matches!(words, Words::Repos) {
        let known: Vec<String> = config.repos.iter().map(|r| r.name.clone()).collect();
        if let Some(m) = check_cmd::unknown_repos(selected.unwrap_or(&args.names), &known) {
            return Err(Failure::Usage(m));
        }
    }

    let started = Instant::now();
    let mut repos = config.repos.clone();
    let mut sources = agora_source::builtin();
    if let Some(selected) = selected.filter(|names| !names.is_empty()) {
        repos.retain(|r| selected.contains(&r.name));
    }
    if let Complete::Selected {
        sources: wanted, ..
    } = complete
    {
        sources.retain(|source| wanted.contains(&source.name()));
    }
    let mut plates = config::plate_facts(&config.plates);
    let mut shapes: Vec<&formats::Format> = config.formats.iter().collect();
    if public {
        shapes.retain(|f| f.is_public(&config.public));
        repos.retain(|r| config.public.contains(&r.name));
        let findings = privacy::inspect(&repos, &[], &config.private, s.home.as_deref());
        if !findings.is_empty() {
            let issues = findings
                .iter()
                .map(|f| format!("{} · {} · {}", f.subject, f.check, f.message))
                .collect::<Vec<_>>();
            return Err(Failure::Error(format!(
                "publication blocked by privacy checks\n  {}",
                issues.join("\n  ")
            )));
        }
        sources.retain(|s| PUBLIC_SOURCES.contains(&s.name()));
        sources.insert(
            0,
            Box::new(privacy::PublicCargo {
                private: config.private.clone(),
            }),
        );
        let of_public = |f: &Fact| {
            let id = f.subject.strip_prefix("crate:").unwrap_or_default();
            id.rsplit_once('/')
                .is_some_and(|(repo, _)| repos.iter().any(|r| r.name == repo))
        };
        plates.retain(of_public);
    }
    let names: Vec<&str> = sources.iter().map(|s| s.name()).collect();
    let Scan {
        mut facts,
        mut problems,
    } = scan::scan(&repos, &sources);
    facts.extend(plates);
    let at = now_rfc3339();
    facts.extend(shapes.iter().flat_map(|f| f.facts(&at)));
    if public {
        scan::redact(&mut problems);
    } else {
        let at = now_rfc3339();
        facts.extend(config.repositories.iter().map(|(checkout, logical)| {
            Fact::new(
                &format!("repo:{checkout}"),
                "config.repository",
                json!(logical),
                "config",
                &at,
            )
        }));
    }
    let needs = match complete {
        _ if public => Some(names.as_slice()),
        Complete::All => Some(names.as_slice()),
        Complete::Only(only) | Complete::Selected { sources: only, .. } => Some(only),
        Complete::Any | Complete::Public => None,
    };
    if let Some(needs) = needs {
        require_complete(&problems, needs)?;
    }
    for p in &problems {
        eprintln!("agora: warning: {}", p.line);
    }

    let millis = started.elapsed().as_millis();
    let roots: Vec<(String, PathBuf)> = repos
        .iter()
        .map(|r| (r.name.clone(), r.path.clone()))
        .collect();
    let mut graph = Graph::from_facts(&facts, &roots);
    if args.spend {
        let touches = sessions_cmd::granted_touches(&config.sessions, &repos)?;
        facts.extend(spend::facts(&graph, &touches, &now_rfc3339()));
        graph = Graph::from_facts(&facts, &roots);
    }
    Ok(Scanned {
        repos,
        facts,
        problems,
        graph,
        roots,
        millis,
    })
}

fn help(_: &Args) -> Outcome {
    print(&format!("{USAGE}\n"))
}

fn brief(args: &Args, s: &Setup) -> Outcome {
    let path = s.history.path(false).map_err(Failure::Error)?;
    brief::run(&path, &s.config.repos, &args.names, &args.brief)
}

fn log(args: &Args, s: &Setup) -> Outcome {
    if args.adopt_legacy {
        return s.history.adopt().map_err(Failure::Error);
    }
    let path = s.history.path(args.public).map_err(Failure::Error)?;
    log_cmd::log(&path, args.json, args.verify, &s.style).map_err(Failure::Error)
}

fn sessions(args: &Args, s: &Setup) -> Outcome {
    let home = s.home.as_deref();
    let allow: Vec<PathBuf> = args
        .allow
        .iter()
        .map(|a| config::expand(&a.to_string_lossy(), home))
        .collect();
    let c = &s.config;
    sessions_cmd::run(
        &c.sessions,
        &c.repos,
        &args.names,
        &allow,
        args.json,
        args.waits,
    )
}

fn home(_: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let summary = ScanSummary {
        millis: scan.millis,
        now: now(),
        version: env!("CARGO_PKG_VERSION"),
    };
    print(&agora_term::render_home(&scan.graph, &summary, &s.style))
}

fn status(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    print(&if args.json {
        pretty(&status_json(&scan.graph, &scan.problems))
    } else {
        agora_term::render_status(&scan.graph, now(), &s.style)
    })
}

fn map(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let graph = &scan.graph;
    print(&if args.json {
        pretty(&map_json(graph, &scan.problems))
    } else if args.matrix {
        agora_term::render_matrix(graph, &s.style)
    } else {
        let layout = StackLayout::build(graph);
        agora_term::render_map(graph, &layout, &Vocab::builtin(), &s.style)
    })
}

fn show(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let shown = find_shown(&scan.graph, &args.names)?;
    print(&if args.json {
        agora_term::render_parts_json(&scan.graph, &shown)
    } else {
        agora_term::render_parts(&scan.graph, &shown, &Vocab::builtin(), &s.style)
    })
}

/// A private entry also keeps each repository's practice and health answers, so one that
/// moved shows.
fn diff(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let (facts, repos) = if args.public {
        let public = &s.config.public;
        (catalogue_cmd::facts(&scan.graph, public), public.len())
    } else {
        let at = now_rfc3339();
        let (answers, health) = std::thread::scope(|scope| {
            let health = scope.spawn(|| health_cmd::facts(&scan.repos, &at));
            let answers = practice::answers(&scan);
            (answers, health.join().expect("the rules do not panic"))
        });
        let mut facts = log_cmd::without_lines(scan.facts);
        for (repo, findings) in &answers {
            facts.extend(agora_work::practice::facts(repo, findings, &at));
        }
        facts.extend(health);
        (facts, scan.repos.len())
    };
    let path = s.history.path(args.public).map_err(Failure::Error)?;
    log_cmd::diff(&path, &facts, repos, args.json, &s.style).map_err(Failure::Error)
}

fn check(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let c = &s.config;
    // Both read the repositories, one its files and one its history, so they run side by side.
    let findings = std::thread::scope(|scope| {
        let stale = scope.spawn(|| stale::inspect(&scan.graph, &scan.repos, &args.names));
        let mut found = privacy::inspect(&scan.repos, &args.names, &c.private, s.home.as_deref());
        found.extend(stale.join().expect("the rule does not panic"));
        found
    });
    let (out, failed) = check_cmd::check(
        &scan.graph,
        &args.names,
        args.json,
        &s.style,
        findings,
        args.policy,
    );
    write_out(&out).map_err(Failure::Error)?;
    Ok(ExitCode::from(u8::from(failed)))
}

fn catalogue(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    catalogue_cmd::catalogue(&scan.graph, &s.config.public, args.output.as_deref())
        .map(|()| ExitCode::SUCCESS)
        .map_err(Failure::Error)
}

fn dupes(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let found = dupes_cmd::twins(&scan.graph, &scan.roots, &args.names, args.min);
    print(&if args.json {
        dupes_cmd::render_json(&found)
    } else {
        agora_term::render_dupes(&found, &s.style)
    })
}

/// Exits 1 when nothing matched.
fn find(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let hits = agora_graph::library::find(&scan.graph, &args.names);
    print(&if args.json {
        find_cmd::render_json(&hits)
    } else {
        agora_term::render_find(&hits, &args.names, &s.style)
    })?;
    Ok(ExitCode::from(u8::from(hits.is_empty())))
}

/// Prints the text; the command succeeded.
fn print(text: &str) -> Outcome {
    write_out(text)
        .map(|()| ExitCode::SUCCESS)
        .map_err(Failure::Error)
}

/// Seconds since 1970, for ages.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Writes text to standard output. A reader that has closed the pipe ends the
/// command quietly; any other write error is returned in plain words.
pub(crate) fn write_out(text: &str) -> Result<(), String> {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => {
            Err(format!("cannot write to standard output: {e}"))
        }
        _ => Ok(()),
    }
}

/// The same value with the members of every object in name order.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(sorted).collect()),
        Value::Object(o) => {
            let mut members: Vec<_> = o.iter().collect();
            members.sort_by(|a, b| a.0.cmp(b.0));
            let mut out = Object::new();
            for (k, v) in members {
                out.insert(k.as_str(), sorted(v));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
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
    let mut s = agora_json::to_string_pretty(&sorted(v));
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

#[cfg(test)]
mod tests {
    use super::{COMMANDS, Flag, full_colour, wants_colour};

    #[test]
    fn every_flag_has_a_command_and_every_command_one_row() {
        for flag in Flag::ALL {
            let owned = COMMANDS.iter().any(|c| c.flags.contains(&flag));
            assert!(flag.global() || owned, "{flag} belongs to no command");
        }
        for (i, row) in COMMANDS.iter().enumerate() {
            assert!(
                COMMANDS[..i].iter().all(|c| c.name != row.name),
                "{}",
                row.name
            );
        }
    }

    #[test]
    fn colour_is_forced_through_a_pipe_unless_turned_off() {
        assert!(wants_colour(false, true, false, false, false));
        assert!(!wants_colour(false, false, false, false, false));
        assert!(wants_colour(false, false, false, true, false));
        assert!(!wants_colour(true, false, false, true, false));
        assert!(!wants_colour(false, false, true, true, false));
        assert!(!wants_colour(false, true, false, false, true));
    }

    #[test]
    fn full_colour_comes_from_colorterm() {
        assert!(full_colour(Some("truecolor")));
        assert!(full_colour(Some("24bit")));
        assert!(!full_colour(Some("256")));
        assert!(!full_colour(None));
    }
}
