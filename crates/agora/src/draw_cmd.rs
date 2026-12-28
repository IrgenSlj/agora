//! `agora draw`: the page, the slide deck, the cube or the bar that opens them, as one HTML
//! file, to a file or a pipe.

use crate::draft_view::{self, Spec};
use crate::{Failure, Outcome, Scanned, Setup, cli::Args, health_cmd, write_out};
use agora_draw::{Checked, Mark, RepoState};
use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::Vocab;
use agora_work::runs::{Last, Said};
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

pub(crate) fn run(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let public = args.public.then_some(s.config.public.as_slice());
    let font = s.config.font.as_deref();
    if args.tabs {
        return write_tabs(args.output.as_deref());
    }
    if args.overview {
        return overview(args, s, &scan);
    }
    let page = if args.slides {
        Page::Slides
    } else if args.cube {
        Page::Cube
    } else {
        Page::Stack
    };
    let spec = view_spec(args)?;
    write_page(
        &scan.graph,
        public,
        font,
        page,
        spec.as_ref(),
        stills(args)?.as_ref(),
        args.output.as_deref(),
    )
}

/// The pictures `--stills` names: the folder's `.svg` files by name, with its `style.css`.
fn stills(args: &Args) -> Result<Option<agora_draw::Stills>, Failure> {
    let Some(dir) = &args.stills else {
        return Ok(None);
    };
    if !args.slides {
        return Err(Failure::Usage("--stills needs --slides".into()));
    }
    let fail = |path: &Path, why: &dyn std::fmt::Display| {
        Failure::Error(format!("cannot use {}: {why}", path.display()))
    };
    let read = |path: &Path| std::fs::read_to_string(path).map_err(|e| fail(path, &e));
    let style = dir.join("style.css");
    let mut stills = agora_draw::Stills::new(read(&style)?).map_err(|e| fail(&style, &e))?;
    let entries = std::fs::read_dir(dir).map_err(|e| fail(dir, &e))?;
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "svg"));
    files.sort();
    for file in files {
        stills.add(read(&file)?).map_err(|e| fail(&file, &e))?;
    }
    if stills.is_empty() {
        return Err(fail(dir, &"no .svg file in it"));
    }
    Ok(Some(stills))
}

/// What the public overview adds to the public scan. No path, branch or change count.
const PUBLIC_NUMBERS: [&str; 3] = ["rust.lines", "git.head", "git.last_commit"];

/// Writes the overview. The public one covers the public repositories and their catalogue's
/// crates: sizes, the commit and what GitHub shows of the checks.
fn overview(args: &Args, s: &Setup, scan: &Scanned) -> Outcome {
    let now = crate::now();
    let vocab = Vocab::builtin();
    let shown = |r: &&agora_source::RepoConfig| !args.public || s.config.public.contains(&r.name);
    let repos: Vec<_> = s.config.repos.iter().filter(shown).collect();
    let cat = args
        .public
        .then(|| agora_graph::catalogue::catalogue(&scan.graph, &s.config.public));
    let listed = |repo: &str, name: &str| {
        cat.as_ref().is_none_or(|cat| {
            let mut of = cat.repos.iter().filter(|r| r.name == repo);
            of.any(|r| r.crates.iter().any(|c| c.name == name))
        })
    };
    let (pages, runs) = std::thread::scope(|scope| {
        let runs = scope.spawn(|| health_cmd::last_ci(&repos, now));
        let pages = health_cmd::answers(&repos);
        (pages, runs.join().expect("a read does not panic"))
    });
    // A public scan reads names, kinds, layers and uses alone. The overview adds three facts to
    // that, each asked for by its key: a crate's lines, and a commit's id and its time.
    let mut facts = Vec::new();
    if args.public {
        let mut sources = agora_source::builtin();
        sources.retain(|s| ["cargo", "git"].contains(&s.name()));
        let of: Vec<_> = repos.iter().map(|r| (*r).clone()).collect();
        facts = crate::scan::scan(&of, &sources).facts;
        facts.retain(|f| PUBLIC_NUMBERS.contains(&f.key.as_str()));
    }
    let number = |subject: &str, node: Option<&agora_model::Node>, key: &str| {
        let read = facts.iter().find(|f| f.key == key && f.subject == subject);
        read.map(|f| f.value.clone())
            .or_else(|| node.and_then(|n| n.attrs.get(key)).cloned())
    };
    let nodes = scan.graph.repos();
    let states: Vec<RepoState> = pages
        .into_iter()
        .zip(runs)
        .map(|((name, health), ci)| {
            let node = nodes.iter().find(|n| n.name == name);
            let attr = |key: &str| number(&format!("repo:{name}"), node.copied(), key);
            let count = |key: &str| attr(key).and_then(|v| v.as_u64()).unwrap_or(0);
            let crates = scan.graph.crates_in(&name);
            let crates = crates.iter().filter(|n| listed(&name, &n.name)).map(|n| {
                let lines = number(&n.id.0, Some(n), "rust.lines");
                (n.name.clone(), lines.and_then(|v| v.as_u64()).unwrap_or(0))
            });
            let waits: Vec<String> = [
                (count("git.changes"), "file changed", "files changed"),
                (
                    count("git.unpushed"),
                    "commit not pushed",
                    "commits not pushed",
                ),
            ]
            .into_iter()
            .filter(|w| w.0 > 0)
            .map(|(n, one, many)| format!("{n} {}", if n == 1 { one } else { many }))
            .collect();
            RepoState {
                crates: crates.collect(),
                tests: health
                    .ok()
                    .map(|h| h.tests.beside + h.tests.own_file + h.tests.folder),
                commit: attr("git.head").map(|head| {
                    let head = head.as_str().unwrap_or_default();
                    let short = head.chars().take(8).collect();
                    (short, count("git.last_commit"))
                }),
                waits: (!waits.is_empty()).then(|| waits.join(", ")),
                checks: ci
                    .ok()
                    .map(|runs| runs.unwrap_or_default().iter().map(checked).collect()),
                name,
            }
        })
        .collect();
    let html = match &cat {
        Some(cat) => agora_draw::render_public_overview(cat, &vocab, &states, now),
        None => {
            let face = s.config.font.as_deref().and_then(heading_font);
            agora_draw::render_overview(&scan.graph, &vocab, face.as_ref(), &states, now)
        }
    };
    match args.output.as_deref() {
        Some(file) => {
            std::fs::write(file, html)
                .map_err(|e| Failure::Error(format!("cannot write {}: {e}", file.display())))?;
            eprintln!(
                "wrote {}  the size and state of {} repositories",
                file.display(),
                states.len()
            );
        }
        None => write_out(&html).map_err(Failure::Error)?,
    }
    Ok(ExitCode::SUCCESS)
}

/// The last run of a check, in the overview's words.
fn checked(run: &Last) -> Checked {
    let (says, mark) = match run.said {
        Said::Green => ("passed".to_string(), Mark::Good),
        Said::Red(1) => ("failed".to_string(), Mark::Bad),
        Said::Red(n) => (format!("failed, {n} in a row"), Mark::Bad),
        Said::Cancelled => ("stopped before it ended".to_string(), Mark::Silent),
        Said::NoMachine => ("no free computer to run on".to_string(), Mark::Silent),
    };
    Checked {
        name: format!("{} {}", run.workflow, agora_term::started_by(&run.event)),
        says,
        mark,
    }
}

/// Which page `agora draw` writes.
#[derive(Clone, Copy)]
enum Page {
    Stack,
    Slides,
    Cube,
}

/// Checks before the scan: a view spec the cube can show, and HTML to a file or a pipe, never
/// to a terminal.
pub(crate) fn check(args: &Args) -> Result<(), Failure> {
    view_spec(args)?;
    stills(args)?;
    if args.output.is_none() && std::io::stdout().is_terminal() {
        return Err(Failure::Usage(
            "agora draw writes HTML: use -o FILE or redirect it".into(),
        ));
    }
    Ok(())
}

/// The `--view` spec, checked against what the page can show. The public cube holds no counts,
/// so it has no size and no colours made from counts; a budget caps text, not a page.
fn view_spec(args: &Args) -> Result<Option<Spec>, Failure> {
    let Some(words) = &args.view else {
        return Ok(None);
    };
    if !args.cube {
        return Err(Failure::Usage("--view needs --cube".into()));
    }
    let spec = draft_view::parse(std::slice::from_ref(words))
        .map_err(|e| Failure::Usage(e.to_string()))?;
    if spec.tokens.is_some() {
        return Err(Failure::Usage(
            "tokens= caps a text answer; a page has no budget".into(),
        ));
    }
    if args.public
        && let Some((key, value)) = spec.page.iter().find(|(k, v)| {
            *k == "size" || (*k == "colour" && matches!(v.as_str(), "balance" | "mix"))
        })
    {
        return Err(Failure::Usage(format!(
            "{key}={value}: the public cube holds no counts"
        )));
    }
    Ok(Some(spec))
}

/// What the spec asks of the cube, its crates picked from the graph the page is drawn from.
fn cube_view(graph: &Graph, spec: Option<&Spec>) -> Result<agora_draw::CubeView, Failure> {
    let Some(spec) = spec else {
        return Ok(agora_draw::CubeView::default());
    };
    let picks = spec.floors.is_some() || !spec.repos.is_empty() || spec.focus.is_some();
    let pick = if picks {
        let nodes = draft_view::pick(graph, spec).map_err(|e| Failure::Usage(e.to_string()))?;
        Some(nodes.into_iter().map(|n| n.id.clone()).collect())
    } else {
        None
    };
    Ok(agora_draw::CubeView {
        pick,
        floors: spec.floors,
        page: spec
            .page
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
        words: spec.text(false),
    })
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

/// Writes the bar, which holds no crate, to the file or to standard output.
fn write_tabs(output: Option<&Path>) -> Result<ExitCode, Failure> {
    let html = agora_draw::render_tabs();
    match output {
        Some(file) => {
            std::fs::write(file, html)
                .map_err(|e| Failure::Error(format!("cannot write {}: {e}", file.display())))?;
            eprintln!("wrote {}  tabs for the pages beside it", file.display());
        }
        None => write_out(&html).map_err(Failure::Error)?,
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes the page to the file, or to standard output.
fn write_page(
    graph: &Graph,
    public: Option<&[String]>,
    font: Option<&Path>,
    page: Page,
    spec: Option<&Spec>,
    stills: Option<&agora_draw::Stills>,
    output: Option<&Path>,
) -> Result<ExitCode, Failure> {
    let face = font.filter(|_| public.is_none()).and_then(heading_font);
    let (html, crates) = match public {
        Some(names) => {
            let cat = agora_graph::catalogue::catalogue(graph, names);
            let crates = cat.repos.iter().map(|r| r.crates.len()).sum::<usize>();
            let vocab = Vocab::builtin();
            let html = match page {
                Page::Stack => agora_draw::render_public(&cat, &vocab),
                Page::Slides => agora_draw::render_public_slides(&cat, &vocab, stills),
                Page::Cube => {
                    let view = cube_view(&agora_draw::public_graph(&cat), spec)?;
                    agora_draw::render_public_cube(&cat, &vocab, &view)
                }
            };
            (html, crates)
        }
        None => {
            let vocab = Vocab::builtin();
            let html = match page {
                Page::Stack => {
                    let layout = StackLayout::build(graph);
                    agora_draw::render_html(graph, &layout, &vocab, face.as_ref())
                }
                Page::Slides => agora_draw::render_slides(graph, &vocab, face.as_ref(), stills),
                Page::Cube => {
                    let view = cube_view(graph, spec)?;
                    agora_draw::render_cube(graph, &vocab, face.as_ref(), &view)
                }
            };
            let crates = graph.nodes().iter().filter(|n| n.id.is_crate()).count();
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
