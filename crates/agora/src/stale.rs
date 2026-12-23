//! Gathers what the `stale` rule compares; only `agora check` asks for it.
use agora_graph::Graph;
use agora_model::{Finding, Level, Value};
use agora_source::RepoConfig;

/// One question for each crate in the selection that may have outgrown its description. The
/// repositories are read side by side: Git walks each one's history.
pub(crate) fn inspect(graph: &Graph, repos: &[RepoConfig], selection: &[String]) -> Vec<Finding> {
    std::thread::scope(|scope| {
        let reads: Vec<_> = repos
            .iter()
            .filter(|repo| selection.is_empty() || selection.contains(&repo.name))
            .map(|repo| scope.spawn(|| one(graph, repo)))
            .collect();
        let done = reads.into_iter();
        done.flat_map(|read| read.join().expect("the rule does not panic"))
            .collect()
    })
}

fn one(graph: &Graph, repo: &RepoConfig) -> Vec<Finding> {
    // Without a commit there is no older comment to compare.
    let repos = graph.repos().into_iter();
    let Some(node) = repos
        .filter(|n| n.attrs.contains_key("git.head"))
        .find(|n| n.name == repo.name)
    else {
        return Vec::new();
    };
    let crates: Vec<_> = graph
        .crates_in(&repo.name)
        .into_iter()
        .filter_map(|c| {
            let dir = c.attrs.get("cargo.manifest_dir").and_then(Value::as_str)?;
            Some((dir, &c.id, c.description.as_deref()?))
        })
        .collect();
    let dirs: Vec<&str> = crates.iter().map(|(dir, ..)| *dir).collect();
    match agora_source::opening::openings(&repo.path, &dirs) {
        Ok(found) => found
            .iter()
            .filter_map(|o| {
                let (_, id, description) = crates.iter().find(|(dir, ..)| *dir == o.dir)?;
                agora_check::stale::finding(id, description, &o.then, &o.now)
            })
            .collect(),
        Err(e) => vec![Finding {
            check: "stale".into(),
            subject: node.id.clone(),
            level: Level::Warn,
            message: format!("{}: its history could not be read: {e}", repo.name),
        }],
    }
}
