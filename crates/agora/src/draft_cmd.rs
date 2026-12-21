//! `agora draft`: the hidden drafts, each a command still earning its place (gear 2).

use crate::cli::Args;
use crate::{
    Failure, Outcome, Scanned, Setup, draft_practice, draft_sweep, draft_view, impact_cmd, print,
};

pub(crate) fn draft(args: &Args, s: &Setup, scan: Scanned) -> Outcome {
    if args.names.first().is_some_and(|n| n == "impact") {
        return impact_cmd::run(args, s, scan);
    }
    if args.names.first().is_some_and(|n| n == "practice") {
        return draft_practice(args, &scan);
    }
    if args.names.first().is_some_and(|n| n == "sweep") {
        return draft_sweep(args, &scan);
    }
    let spec = draft_spec(args)?;
    let text = draft_view::select(&scan.graph, &spec)
        .and_then(|rows| draft_view::render(&spec, &rows))
        .map_err(|e| Failure::Usage(e.to_string()))?;
    print(&text)
}

/// The drafts and the original spelling of `impact`.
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
        Some("sweep") => draft_sweep::keeps(&args.names[1])
            .map(drop)
            .map_err(Failure::Usage),
        Some("view") if args.json => Err(Failure::Usage("draft view has no JSON shape".into())),
        _ => draft_spec(args).map(drop),
    }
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

/// One rule's answer in each wanted repository, with the prompts to fix it.
fn draft_sweep(args: &Args, scan: &Scanned) -> Outcome {
    let rule = &args.names[1];
    let rows: Vec<draft_sweep::Row> = practice(scan, &args.names[2..])?
        .into_iter()
        .filter_map(|(repo, findings)| {
            let path = scan.repos.iter().find(|r| r.name == repo)?.path.clone();
            let finding = findings.into_iter().find(|f| f.rule == rule)?;
            Some(draft_sweep::Row {
                repo,
                path,
                finding,
            })
        })
        .collect();
    if rows.iter().any(|r| {
        r.repo.chars().any(char::is_control)
            || r.path
                .to_str()
                .is_none_or(|p| p.chars().any(char::is_control))
    }) {
        return Err(Failure::Error(
            "sweep requires UTF-8 repository names and paths without control characters".into(),
        ));
    }
    print(&draft_sweep::render(rule, &rows))
}

/// Repository names with their answers.
pub(crate) type Answers = Vec<(String, Vec<draft_practice::Finding>)>;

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
