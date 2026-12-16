//! `agora catalogue`: writes the public crates as canonical JSON.

use agora_graph::Graph;
use agora_graph::catalogue::catalogue as build;
use agora_model::agora_json::{self, ToJson};
use std::path::Path;

/// The message when no repository is marked public.
pub const NO_PUBLIC: &str =
    "no public repositories: mark one with \"public\": true in the configuration";

/// The catalogue as canonical JSON with a final newline.
pub fn render(graph: &Graph, public: &[String]) -> String {
    let mut s = agora_json::to_canonical(&build(graph, public).to_json());
    s.push('\n');
    s
}

/// What `agora diff --public` logs: the catalogue as facts, one per public item besides.
pub fn facts(graph: &Graph, public: &[String]) -> Vec<agora_model::Fact> {
    let cat = build(graph, public);
    let mut facts = agora_graph::catalogue::facts(&cat);
    facts.extend(agora_graph::catalogue::item_facts(&cat));
    facts
}

/// Writes the catalogue to the file, or to standard output.
pub fn catalogue(graph: &Graph, public: &[String], output: Option<&Path>) -> Result<(), String> {
    let text = render(graph, public);
    match output {
        Some(file) => {
            std::fs::write(file, text).map_err(|e| format!("cannot write {}: {e}", file.display()))
        }
        None => crate::write_out(&text),
    }
}
