//! The agora command.
#![forbid(unsafe_code)]

mod brief;
mod catalogue_cmd;
mod check_cmd;
mod config;
mod draft_view;
mod dupes_cmd;
mod find_cmd;
mod log_cmd;
mod privacy;
mod scan;
mod sessions_cmd;
mod spend;

use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::agora_json::{self, Object, ToJson};
use agora_model::{Fact, NodeId, Value, Vocab, json, now_rfc3339};
use agora_term::{ScanSummary, Style};
use scan::{Problem, Scan, require_complete};
use std::ffi::OsString;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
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
  draw [--local | --public] [--spend] [-o FILE]
                   the stack and a card for every crate, as one HTML page;
                   --local is the private default, --public shares structure only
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

/// The commands built in; any other name runs `agora-<name>` from PATH. `draft`
/// is hidden: it holds work in the develop gear and is left out of the help.
const BUILTIN: [&str; 13] = [
    "brief",
    "status",
    "map",
    "show",
    "draw",
    "diff",
    "log",
    "check",
    "catalogue",
    "dupes",
    "find",
    "sessions",
    "draft",
];

struct Args {
    command: Option<String>,
    rest: Vec<OsString>,
    names: Vec<String>,
    json: bool,
    verify: bool,
    adopt_legacy: bool,
    public: bool,
    local: bool,
    plain: bool,
    ascii: bool,
    width: Option<usize>,
    output: Option<PathBuf>,
    min: Option<usize>,
    allow: Vec<PathBuf>,
    spend: bool,
    waits: bool,
    brief: brief::Options,
    policy: agora_check::Policy,
    matrix: bool,
    tokens: Option<usize>,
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
        verify: false,
        adopt_legacy: false,
        public: false,
        local: false,
        plain: false,
        ascii: false,
        width: None,
        output: None,
        min: None,
        allow: Vec::new(),
        spend: false,
        waits: false,
        brief: brief::Options::default(),
        policy: agora_check::Policy::default(),
        matrix: false,
        tokens: None,
        version: false,
    };
    let mut p = lexopt::Parser::from_args(args);
    while let Some(arg) = p.next().map_err(usage)? {
        match arg {
            Long("json") => a.json = true,
            Long("verify") => a.verify = true,
            Long("adopt-legacy") if a.command.as_deref() == Some("log") => a.adopt_legacy = true,
            Long("local") if a.command.as_deref() == Some("draw") => a.local = true,
            Long("public") => a.public = true,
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
            Long("min") if a.command.as_deref() == Some("dupes") => {
                a.min = Some(
                    p.value()
                        .map_err(usage)?
                        .parse()
                        .map_err(|_| Failure::Usage("--min needs a number".into()))?,
                );
            }
            Long("tokens") if a.command.as_deref() == Some("draft") => {
                a.tokens = Some(
                    p.value()
                        .map_err(usage)?
                        .parse()
                        .map_err(|_| Failure::Usage("--tokens needs a number".into()))?,
                );
            }
            Long("full") if a.command.as_deref() == Some("brief") => a.brief.full = true,
            Long("advance") if a.command.as_deref() == Some("brief") => a.brief.advance = true,
            Long(key @ ("since" | "through")) if a.command.as_deref() == Some("brief") => {
                let key = key.to_owned();
                let seq = p
                    .value()
                    .map_err(usage)?
                    .parse()
                    .map_err(|_| Failure::Usage(format!("--{key} needs an entry number")))?;
                if key == "since" {
                    a.brief.since = Some(seq);
                } else {
                    a.brief.through = Some(seq);
                }
            }
            Long("policy") if a.command.as_deref() == Some("check") => {
                a.policy = p
                    .value()
                    .map_err(usage)?
                    .string()
                    .map_err(usage)?
                    .parse()
                    .map_err(|message: &str| Failure::Usage(message.into()))?;
            }
            Long("waits") if a.command.as_deref() == Some("sessions") => a.waits = true,
            Long("allow") if a.command.as_deref() == Some("sessions") => {
                a.allow.push(PathBuf::from(p.value().map_err(usage)?));
            }
            Long("matrix") if a.command.as_deref() == Some("map") => a.matrix = true,
            Long("spend") if matches!(a.command.as_deref(), Some("show" | "draw")) => {
                a.spend = true;
            }
            Short('o') | Long("output")
                if matches!(a.command.as_deref(), Some("draw" | "catalogue")) =>
            {
                a.output = Some(PathBuf::from(p.value().map_err(usage)?));
            }
            Value(v)
                if matches!(
                    a.command.as_deref(),
                    Some("brief" | "show" | "check" | "dupes" | "find" | "sessions" | "draft")
                ) =>
            {
                a.names.push(v.string().map_err(usage)?);
            }
            Value(v) if a.command.is_none() => {
                let v = v.string().map_err(usage)?;
                if v != "help" && !BUILTIN.contains(&v.as_str()) {
                    a.rest = p.raw_args().map_err(usage)?.collect();
                }
                a.command = Some(v);
            }
            _ => return Err(Failure::Usage(arg.unexpected().to_string())),
        }
    }
    Ok(a)
}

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
        ascii: args.ascii,
        width,
    }
}

/// Colour on a terminal, or through a pipe when `CLICOLOR_FORCE` asks. A flag,
/// `NO_COLOR` or a dumb terminal turns it off whatever else is set.
fn wants_colour(flag_off: bool, terminal: bool, no_colour: bool, force: bool, dumb: bool) -> bool {
    !flag_off && !no_colour && !dumb && (terminal || force)
}

fn run() -> Result<ExitCode, Failure> {
    let args = parse(std::env::args_os().skip(1).collect())?;
    if args.version {
        write_out(&format!("agora {}\n", env!("CARGO_PKG_VERSION"))).map_err(Failure::Error)?;
        return Ok(ExitCode::SUCCESS);
    }
    let command = args.command.as_deref();
    if command == Some("help") {
        write_out(&format!("{USAGE}\n")).map_err(Failure::Error)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(name) = command.filter(|c| !BUILTIN.contains(c)) {
        return match external(name, &args.rest) {
            Some(code) => Ok(code),
            None => Err(Failure::Usage(format!("unknown command: {name}"))),
        };
    }
    if command == Some("show") && args.names.is_empty() {
        return Err(Failure::Usage("show needs at least one crate name".into()));
    }
    if command == Some("find") && args.names.is_empty() {
        return Err(Failure::Usage("find needs at least one word".into()));
    }
    let view = if command == Some("draft") {
        Some(draft_spec(&args)?)
    } else {
        None
    };
    if args.verify && command != Some("log") {
        return Err(Failure::Usage("--verify belongs to the log command".into()));
    }
    if args.public && !matches!(command, Some("draw" | "diff" | "log")) {
        return Err(Failure::Usage(
            "--public belongs to the draw, diff and log commands".into(),
        ));
    }
    if args.json && matches!(command, None | Some("draw" | "brief")) {
        return Err(Failure::Usage(
            "--json has no shape here: see docs/json.md for the commands that take it".into(),
        ));
    }
    if args.matrix && args.json {
        return Err(Failure::Usage(
            "--matrix has no JSON shape: map --json carries every use".into(),
        ));
    }
    if args.local && args.public {
        return Err(Failure::Usage("choose either --local or --public".into()));
    }
    if args.spend && args.public {
        return Err(Failure::Usage(
            "--spend is private: it cannot go with --public".into(),
        ));
    }
    let style = style_of(&args);
    if args.adopt_legacy && (args.public || args.verify || args.json) {
        return Err(Failure::Usage(
            "log --adopt-legacy is a private copy operation with text output".into(),
        ));
    }

    if command == Some("draw") && args.output.is_none() && std::io::stdout().is_terminal() {
        return Err(Failure::Usage(
            "agora draw writes HTML: use -o FILE or redirect it".into(),
        ));
    }

    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let config_path = std::env::var_os("AGORA_CONFIG").map(PathBuf::from);
    let cwd = std::env::current_dir().map_err(|e| Failure::Error(e.to_string()))?;
    let config =
        config::load(config_path.as_deref(), home.as_deref(), &cwd).map_err(Failure::Error)?;
    let history = log_cmd::History {
        collection: config.collection,
        project: config.unconfigured.then(|| config.repos[0].path.clone()),
    };
    if command == Some("log") {
        if args.adopt_legacy {
            return history.adopt().map_err(Failure::Error);
        }
        return log_cmd::log(
            &history.path(args.public).map_err(Failure::Error)?,
            args.json,
            args.verify,
            &style,
        )
        .map_err(Failure::Error);
    }
    let mut repos = config.repos;
    if command == Some("brief") {
        return brief::run(
            &history.path(false).map_err(Failure::Error)?,
            &repos,
            &args.names,
            &args.brief,
        );
    }
    if command == Some("sessions") {
        let home = home.as_deref();
        let allow: Vec<PathBuf> = args
            .allow
            .iter()
            .map(|a| config::expand(&a.to_string_lossy(), home))
            .collect();
        return sessions_cmd::run(
            &config.sessions,
            &repos,
            &args.names,
            &allow,
            args.json,
            args.waits,
        );
    }
    let wants_public =
        command == Some("catalogue") || (matches!(command, Some("draw" | "diff")) && args.public);
    if wants_public && config.public.is_empty() {
        return Err(Failure::Error(catalogue_cmd::NO_PUBLIC.into()));
    }
    if matches!(command, Some("check" | "dupes")) {
        let known: Vec<String> = repos.iter().map(|r| r.name.clone()).collect();
        if let Some(m) = check_cmd::unknown_repos(&args.names, &known) {
            return Err(Failure::Usage(m));
        }
    }

    let started = Instant::now();
    let mut sources = agora_source::builtin();
    let mut plates = config::plate_facts(&config.plates);
    if wants_public {
        repos.retain(|r| config.public.contains(&r.name));
        let findings = privacy::inspect(&repos, &[], &config.private, home.as_deref());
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
    if wants_public {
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
    match command {
        Some("diff" | "catalogue") => require_complete(&problems, &names)?,
        Some("draw") if args.public => require_complete(&problems, &names)?,
        Some("check") => require_complete(&problems, &CHECK_SOURCES)?,
        _ => {}
    }
    for p in &problems {
        eprintln!("agora: warning: {}", p.line);
    }
    if command == Some("diff") && !args.public {
        return log_cmd::diff(
            &history.path(false).map_err(Failure::Error)?,
            &facts,
            repos.len(),
            args.json,
            &style,
        )
        .map_err(Failure::Error);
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
    if command == Some("diff") {
        let public = catalogue_cmd::facts(&graph, &config.public);
        return log_cmd::diff(
            &history.path(true).map_err(Failure::Error)?,
            &public,
            config.public.len(),
            args.json,
            &style,
        )
        .map_err(Failure::Error);
    }
    if command == Some("catalogue") {
        return catalogue_cmd::catalogue(&graph, &config.public, args.output.as_deref())
            .map(|()| ExitCode::SUCCESS)
            .map_err(Failure::Error);
    }
    if command == Some("dupes") {
        let found = dupes_cmd::twins(&graph, &roots, &args.names, args.min);
        let text = if args.json {
            dupes_cmd::render_json(&found)
        } else {
            agora_term::render_dupes(&found, &style)
        };
        return write_out(&text)
            .map(|()| ExitCode::SUCCESS)
            .map_err(Failure::Error);
    }
    if command == Some("find") {
        let hits = agora_graph::library::find(&graph, &args.names);
        let text = if args.json {
            find_cmd::render_json(&hits)
        } else {
            agora_term::render_find(&hits, &args.names, &style)
        };
        write_out(&text).map_err(Failure::Error)?;
        return Ok(ExitCode::from(u8::from(hits.is_empty())));
    }
    if let Some(spec) = view {
        let text = draft_view::select(&graph, &spec)
            .and_then(|rows| draft_view::render(&spec, &rows))
            .map_err(|e| Failure::Usage(e.to_string()))?;
        write_out(&text).map_err(Failure::Error)?;
        return Ok(ExitCode::SUCCESS);
    }
    if command == Some("check") {
        let findings = privacy::inspect(&repos, &args.names, &config.private, home.as_deref());
        let (out, failed) = check_cmd::check(
            &graph,
            &args.names,
            args.json,
            &style,
            findings,
            args.policy,
        );
        write_out(&out).map_err(Failure::Error)?;
        return Ok(ExitCode::from(u8::from(failed)));
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());

    let shown = if command == Some("show") {
        find_shown(&graph, &args.names)?
    } else {
        Vec::new()
    };
    if command == Some("draw") {
        let public = args.public.then_some(config.public.as_slice());
        return draw(
            &graph,
            public,
            config.font.as_deref(),
            args.output.as_deref(),
        );
    }
    let out = match command {
        Some("show") if args.json => agora_term::render_parts_json(&graph, &shown),
        Some("show") => agora_term::render_parts(&graph, &shown, &Vocab::builtin(), &style),
        Some("status") if args.json => pretty(&status_json(&graph, &problems)),
        Some("status") => agora_term::render_status(&graph, now, &style),
        Some("map") if args.json => pretty(&map_json(&graph, &problems)),
        Some("map") if args.matrix => agora_term::render_matrix(&graph, &style),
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
    write_out(&out).map_err(Failure::Error)?;
    Ok(ExitCode::SUCCESS)
}

/// The spec of `agora draft view`, with `--tokens` folded in.
fn draft_spec(args: &Args) -> Result<draft_view::Spec, Failure> {
    let Some(("view", words)) = args.names.split_first().map(|(n, w)| (n.as_str(), w)) else {
        return Err(Failure::Usage("draft holds one draft: view SPEC".into()));
    };
    let mut words = words.to_vec();
    if let Some(n) = args.tokens {
        words.push(format!("tokens={n}"));
    }
    draft_view::parse(&words).map_err(|e| Failure::Usage(e.to_string()))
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

/// Reads the heading font, or says why it cannot be used and goes on without it.
fn heading_font(path: &Path) -> Option<agora_draw::FontFace> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let face = std::fs::read(path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| agora_draw::FontFace::new(ext, bytes).map_err(|e| e.to_string()));
    match face {
        Ok(face) => Some(face),
        Err(e) => {
            eprintln!(
                "agora: warning: cannot use font {}: {e}; headings use monospace",
                path.display()
            );
            None
        }
    }
}

/// Writes the page to the file, or to standard output.
fn draw(
    graph: &Graph,
    public: Option<&[String]>,
    font: Option<&Path>,
    output: Option<&Path>,
) -> Result<ExitCode, Failure> {
    let face = font.filter(|_| public.is_none()).and_then(heading_font);
    let (html, crates) = match public {
        Some(names) => {
            let cat = agora_graph::catalogue::catalogue(graph, names);
            let crates = cat.repos.iter().map(|r| r.crates.len()).sum::<usize>();
            let html = agora_draw::render_public(&cat, &Vocab::builtin());
            (html, crates)
        }
        None => {
            let layout = StackLayout::build(graph);
            let html = agora_draw::render_html(graph, &layout, &Vocab::builtin(), face.as_ref());
            let crates = graph.nodes().iter().filter(|n| !n.id.is_repo()).count();
            (html, crates)
        }
    };
    match output {
        Some(file) => {
            std::fs::write(file, html)
                .map_err(|e| Failure::Error(format!("cannot write {}: {e}", file.display())))?;
            let headings = if face.is_some() {
                "in Confu"
            } else {
                "in monospace"
            };
            eprintln!(
                "wrote {}  {} {}  headings {headings}",
                file.display(),
                crates,
                if crates == 1 { "crate" } else { "crates" }
            );
        }
        None => write_out(&html).map_err(Failure::Error)?,
    }
    Ok(ExitCode::SUCCESS)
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
    use super::wants_colour;

    #[test]
    fn colour_is_forced_through_a_pipe_unless_turned_off() {
        assert!(wants_colour(false, true, false, false, false));
        assert!(!wants_colour(false, false, false, false, false));
        assert!(wants_colour(false, false, false, true, false));
        assert!(!wants_colour(true, false, false, true, false));
        assert!(!wants_colour(false, false, true, true, false));
        assert!(!wants_colour(false, true, false, false, true));
    }
}
