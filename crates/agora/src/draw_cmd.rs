//! `agora draw`: the page, the slide deck, the cube or the bar that opens them, as one HTML
//! file, to a file or a pipe.

use crate::draft_view::{self, Spec};
use crate::{Failure, Outcome, Scanned, Setup, cli::Args, write_out};
use agora_graph::Graph;
use agora_layout::StackLayout;
use agora_model::Vocab;
use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

pub(crate) fn run(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    let public = args.public.then_some(s.config.public.as_slice());
    let font = s.config.font.as_deref();
    if args.tabs {
        return write_tabs(args.output.as_deref());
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
        args.output.as_deref(),
    )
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
            eprintln!(
                "wrote {}  tabs for stack.html, cube.html and slides.html",
                file.display()
            );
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
                Page::Slides => agora_draw::render_public_slides(&cat, &vocab),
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
                Page::Slides => agora_draw::render_slides(graph, &vocab, face.as_ref()),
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
