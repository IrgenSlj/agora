//! `agora draft`: the hidden drafts, each a command still earning its place (gear 2).

use crate::cli::Args;
use crate::{Failure, Outcome, Scanned, Setup, draft_impact, draft_practice, draft_view, print};

pub(crate) fn draft(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    if args.names.first().is_some_and(|n| n == "impact") {
        return draft_impact(args, s, &scan);
    }
    if args.names.first().is_some_and(|n| n == "practice") {
        return draft_practice(args, &scan);
    }
    let spec = draft_spec(args)?;
    let text = draft_view::select(&scan.graph, &spec)
        .and_then(|rows| draft_view::render(&spec, &rows))
        .map_err(|e| Failure::Usage(e.to_string()))?;
    print(&text)
}

/// The drafts: `view SPEC` (text only), `impact REPO/CRATE` and `practice [REPO...]`.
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
        Some("view") if args.json => Err(Failure::Usage("draft view has no JSON shape".into())),
        _ => draft_spec(args).map(drop),
    }
}

/// A crate gone from the map is looked up in the private log.
fn draft_impact(args: &Args, s: &Setup, scan: &Scanned) -> Outcome {
    let id = draft_impact::target(&scan.graph, &args.names[1]).map_err(Failure::Error)?;
    let log = if scan.graph.node(&id).is_some() {
        None
    } else {
        let path = s.history.path(false).map_err(Failure::Error)?;
        Some(agora_log::Log::open(&path).map_err(|e| Failure::Error(e.to_string()))?)
    };
    let report = draft_impact::report(scan, &id, log.as_ref()).map_err(Failure::Error)?;
    print(&if args.json {
        draft_impact::render_json(&report)
    } else {
        draft_impact::render(&report)
    })
}

/// Each repository's habits, read from its own files; names keep only those repositories.
fn draft_practice(args: &Args, scan: &Scanned) -> Outcome {
    let all = practice(scan, &args.names[1..])?;
    print(&draft_practice::render(&all))
}

/// Each repository's practice answers, in configuration order; no names means all.
pub(crate) fn practice(scan: &Scanned, wanted: &[String]) -> Result<Answers, Failure> {
    if let Some(name) = wanted
        .iter()
        .find(|w| !scan.repos.iter().any(|r| &r.name == *w))
    {
        return Err(Failure::Usage(format!("no repository named {name}")));
    }
    Ok(scan
        .repos
        .iter()
        .filter(|r| wanted.is_empty() || wanted.contains(&r.name))
        .map(|r| {
            let crates: Vec<(String, String)> = scan
                .graph
                .nodes()
                .iter()
                .filter(|n| !n.id.is_repo() && n.id.repository() == Some(r.name.as_str()))
                .filter_map(|n| {
                    let dir = n.attrs.get("cargo.manifest_dir")?.as_str()?;
                    Some((n.name.clone(), dir.to_string()))
                })
                .collect();
            let files = draft_practice::read(&r.path, &crates);
            (r.name.clone(), draft_practice::assess(&files))
        })
        .collect())
}

/// Repository names with their answers.
pub(crate) type Answers = Vec<(String, Vec<draft_practice::Finding>)>;

/// The spec of `agora draft view`, with `--tokens` folded in.
fn draft_spec(args: &Args) -> Result<draft_view::Spec, Failure> {
    let Some(("view", words)) = args.names.split_first().map(|(n, w)| (n.as_str(), w)) else {
        return Err(Failure::Usage(
            "draft holds three drafts: view SPEC, impact REPO/CRATE and practice [REPO...]".into(),
        ));
    };
    let mut words = words.to_vec();
    if let Some(n) = args.tokens {
        words.push(format!("tokens={n}"));
    }
    draft_view::parse(&words).map_err(|e| Failure::Usage(e.to_string()))
}
