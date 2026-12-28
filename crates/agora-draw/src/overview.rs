//! The overview: how big the repositories are and how they stand, on one page without a script.
//! The caller brings the numbers; this module only lays them out.

use crate::text::{esc, plural, slot_in};
use agora_graph::Graph;
use agora_model::{Node, Vocab, rfc3339};
use std::fmt::Write;

/// What one repository measures and how it stands.
#[derive(Clone, Debug, Default)]
pub struct RepoState {
    /// The repository's name, as in the graph.
    pub name: String,
    /// Its crates and the lines of Rust in each.
    pub crates: Vec<(String, u64)>,
    /// Its tests, or `None` when its files could not be read.
    pub tests: Option<usize>,
    /// The commit drawn and when it was made, in seconds since 1970.
    pub commit: Option<(String, u64)>,
    /// What waits on this computer, in words: never on the public page.
    pub waits: Option<String>,
    /// What the last runs of its checks said, or `None` when they were not read.
    pub checks: Option<Vec<Checked>>,
}

/// What the last run of one check said.
#[derive(Clone, Debug)]
pub struct Checked {
    /// The check's name and what started it.
    pub name: String,
    /// What it said, in words.
    pub says: String,
    /// How it stands.
    pub mark: Mark,
}

/// How a check stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// It passed.
    Good,
    /// It said nothing: stopped, or no computer was free.
    Silent,
    /// It failed.
    Bad,
}

impl RepoState {
    fn lines(&self) -> u64 {
        self.crates.iter().map(|c| c.1).sum()
    }
}

/// The overview's own styles.
pub(crate) const CSS: &str = "\
body{font-family:ui-sans-serif,system-ui,sans-serif}
h1,h2,h3{color:var(--text)}
code{font-family:ui-monospace,monospace}
.totals{display:grid;grid-template-columns:repeat(auto-fit,minmax(130px,1fr));margin:22px 0 0;border:2.4px solid var(--text)}
.totals div{padding:12px 16px;border-left:1px solid var(--line)}
.totals b{display:block;font:400 30px/1.2 var(--head);color:var(--text)}
.totals span{color:var(--dim)}
.sizes{display:grid;grid-template-columns:max-content 1fr max-content;gap:8px 14px;align-items:center}
.bar{display:flex;height:40px;border:1.7px solid var(--text);background:var(--series)}
.bar i{flex:1 1 0;min-width:0;overflow:hidden;white-space:nowrap;font:normal 11px/36px ui-monospace,monospace;color:#131314;padding-left:5px;border-left:1px solid color-mix(in srgb,var(--series),#131314 45%);background:color-mix(in srgb,var(--series),#fff 34%)}
.bar i:first-child{border-left:0}
.bar i:nth-child(even){background:color-mix(in srgb,var(--series),#fff 48%)}
.bar .tiny{padding:0;font-size:0}
.num{font-family:ui-monospace,monospace;text-align:right}
.states{display:grid;grid-template-columns:repeat(auto-fill,minmax(300px,1fr));gap:14px}
.state{border:1.7px solid var(--text);border-top:7px solid var(--series);background:var(--panel);padding:12px 16px}
.state dl{margin:8px 0 0}
.state ul{margin:10px 0 0;padding:8px 0 0;border-top:1px solid var(--line)}
.state li{display:grid;grid-template-columns:14px 1fr;gap:8px;margin:3px 0}
.state li::before{content:\"\";width:10px;height:10px;margin-top:5px;background:var(--mark);border:1px solid var(--text)}
.good{--mark:var(--ok)}.silent{--mark:var(--raised)}.bad{--mark:var(--fail)}
table{border-collapse:collapse;width:100%}
td,th{padding:5px 12px;text-align:left;border-bottom:1px solid var(--line);font-weight:normal}
th{color:var(--dim)}td.n,th.n{text-align:right;font-family:ui-monospace,monospace}
tr:last-child td{border:0}
.scroll{border-radius:0}
@media(max-width:560px){body{padding:14px}.sizes{grid-template-columns:1fr max-content}.sizes .bar{grid-column:1/-1;order:0}.sizes .num{order:0}}
";

/// A number with a comma every three digits.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn day(at: u64) -> String {
    rfc3339(at).chars().take(10).collect()
}

/// The page's main content. Repositories keep the graph's order, so their colours match the
/// other pages; `at` is when the numbers were read.
pub(crate) fn body(graph: &Graph, vocab: &Vocab, states: &[RepoState], at: u64) -> String {
    let repos = graph.repos();
    let known: Vec<&RepoState> = repos
        .iter()
        .filter_map(|r| states.iter().find(|s| s.name == r.name))
        .collect();
    let crates: Vec<&Node> = graph.nodes().iter().filter(|n| n.id.is_crate()).collect();
    let uses: usize = crates.iter().map(|n| graph.uses(&n.id).len()).sum();
    let lines: u64 = known.iter().map(|s| s.lines()).sum();
    let tests: usize = known.iter().filter_map(|s| s.tests).sum();
    let mut out = String::from("<div class=\"totals\">");
    for (n, one, many) in [
        (repos.len() as u64, "repository", "repositories"),
        (crates.len() as u64, "crate", "crates"),
        (lines, "line of Rust", "lines of Rust"),
        (tests as u64, "test", "tests"),
        (uses as u64, "use between crates", "uses between crates"),
        (
            graph.layer_violations().len() as u64,
            "use against the layers",
            "uses against the layers",
        ),
    ] {
        let _ = write!(
            out,
            "<div><b>{}</b><span>{}</span></div>",
            grouped(n),
            if n == 1 { one } else { many }
        );
    }
    let _ = writeln!(out, "</div>\n<p class=\"hint\">Read on {}.</p>", day(at));

    sizes(&mut out, graph, &known);
    out.push_str("<section>\n<h2>STATE</h2>\n<div class=\"states\">\n");
    for state in &known {
        card(&mut out, graph, state);
    }
    out.push_str("</div>\n</section>\n");
    layers(&mut out, vocab, &known, &crates);
    out
}

fn series(graph: &Graph, repo: &str) -> String {
    format!("--series:var(--repo{})", slot_in(graph, repo))
}

/// One bar per repository, as long as its lines, cut into its crates, the biggest first.
fn sizes(out: &mut String, graph: &Graph, known: &[&RepoState]) {
    let most = known.iter().map(|s| s.lines()).max().unwrap_or(0);
    if most == 0 {
        return;
    }
    out.push_str("<section>\n<h2>SIZE</h2>\n<div class=\"sizes\">\n");
    for state in known.iter().filter(|s| s.lines() > 0) {
        let whole = state.lines();
        let share = whole as f64 / most as f64 * 100.0;
        let _ = write!(
            out,
            "<span>{}</span><div class=\"bar\" style=\"{};width:{share:.1}%\">",
            esc(&state.name),
            series(graph, &state.name)
        );
        let mut crates: Vec<&(String, u64)> = state.crates.iter().filter(|c| c.1 > 0).collect();
        crates.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (name, lines) in crates {
            // A name needs about a character for each 0.75% of the longest bar.
            let room = *lines as f64 / most as f64 * 100.0;
            let tiny = room < name.chars().count() as f64 * 0.75 + 0.8;
            let _ = write!(
                out,
                "<i style=\"flex-grow:{lines}\"{} title=\"{name}: {} lines\">{name}</i>",
                if tiny { " class=\"tiny\"" } else { "" },
                grouped(*lines),
                name = esc(name)
            );
        }
        let _ = writeln!(out, "</div><span class=\"num\">{}</span>", grouped(whole));
    }
    out.push_str("</div>\n<p class=\"hint\">Lines of Rust, one piece per crate, the biggest first.</p>\n</section>\n");
}

fn card(out: &mut String, graph: &Graph, state: &RepoState) {
    let _ = write!(
        out,
        "<article class=\"state\" style=\"{}\"><h3>{}</h3><dl>",
        series(graph, &state.name),
        esc(&state.name)
    );
    let mut row = |term: &str, says: &str| {
        let _ = write!(out, "<dt>{term}</dt><dd>{}</dd>", esc(says));
    };
    if state.crates.is_empty() {
        row("holds", "no Rust crate");
    } else {
        let count = plural(state.crates.len(), "crate", "crates");
        row(
            "holds",
            &format!("{count}, {} lines", grouped(state.lines())),
        );
        if let Some(tests) = state.tests {
            row("tests", &grouped(tests as u64));
        }
        // Which other repositories its crates use.
        let mut others: Vec<String> = Vec::new();
        for repo in graph.repos().iter().filter(|r| r.name != state.name) {
            let own = graph.crates_in(&state.name);
            let to = |n: &&Node| {
                let used = graph.uses(&n.id);
                used.iter()
                    .filter(|id| id.repository() == Some(&repo.name))
                    .count()
            };
            let n: usize = own.iter().map(to).sum();
            if n > 0 {
                others.push(format!("{} ({n})", repo.name));
            }
        }
        row(
            "uses",
            &if others.is_empty() {
                "no other repository".to_string()
            } else {
                others.join(", ")
            },
        );
    }
    if let Some((head, at)) = &state.commit {
        row("code", &format!("{head} of {}", day(*at)));
    }
    if let Some(waits) = &state.waits {
        row("waits", waits);
    }
    out.push_str("</dl><ul>");
    match &state.checks {
        None => {
            out.push_str("<li class=\"silent\"><span>The checks' last runs were not read.</span>")
        }
        Some(checks) if checks.is_empty() => {
            out.push_str("<li class=\"silent\"><span>No check runs on it.</span>");
        }
        Some(checks) => {
            // Those that passed are one line; each of the others has its own.
            let good = checks.iter().filter(|c| c.mark == Mark::Good).count();
            if good > 0 {
                let _ = write!(
                    out,
                    "<li class=\"good\"><span>{} passed</span></li>",
                    plural(good, "check", "checks")
                );
            }
            for c in checks.iter().filter(|c| c.mark != Mark::Good) {
                let class = if c.mark == Mark::Bad { "bad" } else { "silent" };
                let _ = write!(
                    out,
                    "<li class=\"{class}\"><span>{}: {}</span></li>",
                    esc(&c.name),
                    esc(&c.says)
                );
            }
        }
    }
    out.push_str("</ul></article>\n");
}

/// How many crates each repository has on each layer, the highest first.
fn layers(out: &mut String, vocab: &Vocab, known: &[&RepoState], crates: &[&Node]) {
    let known: Vec<&RepoState> = known
        .iter()
        .copied()
        .filter(|s| !s.crates.is_empty())
        .collect();
    out.push_str("<section>\n<h2>LAYERS</h2>\n<div class=\"scroll\"><table>\n<tr><th>Layer</th>");
    for s in &known {
        let _ = write!(out, "<th class=\"n\">{}</th>", esc(&s.name));
    }
    out.push_str("</tr>\n");
    let count = |repo: &str, layer: Option<u8>| {
        let on = |n: &&&Node| n.repo == repo && n.layer == layer;
        crates.iter().filter(on).count()
    };
    let mut rows: Vec<(Option<u8>, String)> = vocab
        .layers
        .iter()
        .map(|l| (Some(l.n), format!("L{} {}", l.n, l.name)))
        .collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    rows.push((None, "no layer yet".into()));
    for (layer, name) in rows {
        let counts: Vec<usize> = known.iter().map(|s| count(&s.name, layer)).collect();
        if counts.iter().all(|n| *n == 0) {
            continue;
        }
        let _ = write!(out, "<tr><td>{}</td>", esc(&name));
        for n in counts {
            let n = if n == 0 { "·".into() } else { n.to_string() };
            let _ = write!(out, "<td class=\"n\">{n}</td>");
        }
        out.push_str("</tr>\n");
    }
    out.push_str("</table></div>\n<p class=\"hint\">Crates on each layer. A crate uses only its own layer and the ones below.</p>\n</section>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_grouped_by_three() {
        assert_eq!(grouped(7), "7");
        assert_eq!(grouped(1234), "1,234");
        assert_eq!(grouped(123_456), "123,456");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}
