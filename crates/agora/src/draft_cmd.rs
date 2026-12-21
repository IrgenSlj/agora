//! `agora draft`: the hidden drafts, each a command still earning its place (gear 2).

use crate::cli::Args;
use crate::{Failure, Outcome, Scanned, Setup, draft_view, print, sweep_cmd};

/// Route validated legacy spellings through the same command table and scan policy.
/// Keep the original command name for prompts used by existing scripts.
pub(crate) fn promoted(args: &mut Args) -> Option<String> {
    (args.command.as_deref() == Some("draft")
        && matches!(
            args.names.first().map(String::as_str),
            Some("impact" | "practice" | "sweep")
        ))
    .then(|| args.names.remove(0))
}

pub(crate) fn draft(args: &Args, _: &Setup, scan: Scanned) -> Outcome {
    let spec = draft_spec(args)?;
    let text = draft_view::select(&scan.graph, &spec)
        .and_then(|rows| draft_view::render(&spec, &rows))
        .map_err(|e| Failure::Usage(e.to_string()))?;
    print(&text)
}

/// Validate the draft and legacy spellings before dispatch.
pub(crate) fn draft_check(args: &Args) -> Result<(), Failure> {
    match args.names.first().map(String::as_str) {
        Some("impact") if args.names.len() == 2 && args.tokens.is_none() => Ok(()),
        Some("impact") => Err(Failure::Usage(
            "draft impact takes one crate, REPO/CRATE; its only flag is --json".into(),
        )),
        Some("practice") if !args.json && args.tokens.is_none() => Ok(()),
        Some("practice") => Err(Failure::Usage(
            "draft practice takes repository names and no flags".into(),
        )),
        Some("sweep") if args.names.len() < 2 || args.json || args.tokens.is_some() => {
            Err(Failure::Usage(
                "draft sweep takes one rule, then repository names, and no flags".into(),
            ))
        }
        Some("sweep") => sweep_cmd::keeps(&args.names[1])
            .map(drop)
            .map_err(Failure::Usage),
        Some("view") if args.json => Err(Failure::Usage("draft view has no JSON shape".into())),
        _ => draft_spec(args).map(drop),
    }
}

/// The spec of `agora draft view`, with `--tokens` folded in.
fn draft_spec(args: &Args) -> Result<draft_view::Spec, Failure> {
    let Some(("view", words)) = args.names.split_first().map(|(n, w)| (n.as_str(), w)) else {
        return Err(Failure::Usage(
            "draft holds four drafts: view SPEC, impact REPO/CRATE, practice [REPO...] and \
             sweep RULE [REPO...]"
                .into(),
        ));
    };
    let mut words = words.to_vec();
    if let Some(n) = args.tokens {
        words.push(format!("tokens={n}"));
    }
    draft_view::parse(&words).map_err(|e| Failure::Usage(e.to_string()))
}
