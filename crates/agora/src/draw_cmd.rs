//! `agora draw`: the page or the slide deck as one HTML file, to a file or a pipe.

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
    write_page(
        &scan.graph,
        public,
        font,
        args.slides,
        args.output.as_deref(),
    )
}

/// `agora draw` writes HTML to a file or a pipe, never to a terminal.
pub(crate) fn html_target(args: &Args) -> Result<(), Failure> {
    if args.output.is_none() && std::io::stdout().is_terminal() {
        return Err(Failure::Usage(
            "agora draw writes HTML: use -o FILE or redirect it".into(),
        ));
    }
    Ok(())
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
fn write_page(
    graph: &Graph,
    public: Option<&[String]>,
    font: Option<&Path>,
    slides: bool,
    output: Option<&Path>,
) -> Result<ExitCode, Failure> {
    let face = font.filter(|_| public.is_none()).and_then(heading_font);
    let (html, crates) = match public {
        Some(names) => {
            let cat = agora_graph::catalogue::catalogue(graph, names);
            let crates = cat.repos.iter().map(|r| r.crates.len()).sum::<usize>();
            let html = if slides {
                agora_draw::render_public_slides(&cat, &Vocab::builtin())
            } else {
                agora_draw::render_public(&cat, &Vocab::builtin())
            };
            (html, crates)
        }
        None => {
            let html = if slides {
                agora_draw::render_slides(graph, &Vocab::builtin(), face.as_ref())
            } else {
                let layout = StackLayout::build(graph);
                agora_draw::render_html(graph, &layout, &Vocab::builtin(), face.as_ref())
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
