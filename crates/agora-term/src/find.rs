//! The find screen: public items whose name holds every word, by repository.

use super::{Style, Tone, cut_left, cut_right, footer, heading, len, pad, plural};
use agora_graph::library::Hit;

/// Columns a cut name or place keeps at least.
const MIN_CELL: usize = 12;

/// The find screen: a heading with the words, then each repository and its items,
/// one line each: kind, name, crate and `path:line`. A long name is cut at its end,
/// a long place at its start, so a line never wraps.
pub fn render_find(hits: &[Hit], words: &[String], style: &Style) -> String {
    let mut out = heading(style, "FIND", Tone::Bright, &words.join(" "));
    let mut repos: Vec<&str> = hits.iter().map(|h| h.repo.as_str()).collect();
    repos.dedup();
    let place = |h: &Hit| format!("{}:{}", h.path, h.line);
    let widest = |f: &dyn Fn(&Hit) -> usize| hits.iter().map(f).max().unwrap_or(0);
    let kind_w = widest(&|h| len(&h.kind));
    let crate_w = widest(&|h| len(&h.krate));
    let name_max = widest(&|h| len(&h.name));
    let place_max = widest(&|h| len(&place(h)));
    // Indent, kind, name, crate and place, with two spaces between.
    let left = style.width.saturating_sub(2 + kind_w + 2 + 2 + crate_w + 2);
    let name_w = name_max.min(left.saturating_sub(place_max).max(left / 2).max(MIN_CELL));
    let place_room = left.saturating_sub(name_w).max(MIN_CELL);
    for repo in &repos {
        out.push('\n');
        out.push_str(&style.paint(Tone::Bright, repo));
        out.push('\n');
        for h in hits.iter().filter(|h| h.repo == *repo) {
            let name = cut_right(&h.name, name_w, style.ascii);
            out.push_str(&format!(
                "  {}  {}{}  {}  {}\n",
                style.paint(Tone::Muted, &pad(&h.kind, kind_w)),
                style.paint(Tone::Bright, &name),
                " ".repeat(name_w - len(&name)),
                style.paint(Tone::Normal, &pad(&h.krate, crate_w)),
                style.paint(Tone::Muted, &cut_left(&place(h), place_room, style.ascii)),
            ));
        }
    }
    if hits.is_empty() {
        out.push('\n');
        out.push_str(&style.paint(Tone::Muted, "no public item's name holds every word"));
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&footer(
        style,
        &[
            ("FOUND", plural(hits.len(), "item", "items"), Tone::Normal),
            ("REPOS", repos.len().to_string(), Tone::Normal),
        ],
    ));
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::tests::{golden, style};

    fn hit(repo: &str, krate: &str, kind: &str, name: &str, path: &str, line: u32) -> Hit {
        Hit {
            repo: repo.into(),
            krate: krate.into(),
            kind: kind.into(),
            name: name.into(),
            path: path.into(),
            line,
        }
    }

    pub(crate) fn hits() -> Vec<Hit> {
        vec![
            hit("alpha", "core", "fn", "parse", "src/lib.rs", 4),
            hit("alpha", "core", "struct", "Parser", "src/parse.rs", 18),
            hit(
                "alpha",
                "tool",
                "method",
                "parse_every_argument_the_user_typed_on_the_command_line",
                "src/deeply/nested/folders/of/modules/args.rs",
                120,
            ),
            hit("beta", "lib", "trait", "Parse", "src/read.rs", 7),
        ]
    }

    pub(crate) fn words() -> Vec<String> {
        vec!["parse".into()]
    }

    #[test]
    fn find_goldens() {
        golden("find.txt", &render_find(&hits(), &words(), &style()));
        let ascii = Style {
            ascii: true,
            width: 60,
            ..style()
        };
        golden("find_ascii.txt", &render_find(&hits(), &words(), &ascii));
        golden("find_none.txt", &render_find(&[], &words(), &style()));
    }

    #[test]
    fn find_lines_fit_the_width() {
        for width in [50, 60, 80] {
            let s = Style { width, ..style() };
            let out = render_find(&hits(), &words(), &s);
            for line in out.lines() {
                assert!(len(line) <= width, "{width}: {line}");
            }
        }
    }

    #[test]
    fn find_groups_by_repository() {
        let out = render_find(&hits(), &words(), &style());
        let alpha = out.find("\nalpha\n").expect("alpha heading");
        let beta = out.find("\nbeta\n").expect("beta heading");
        assert!(alpha < beta);
        assert!(out.contains("FOUND 4 items"));
        assert!(out.contains("REPOS 2"));
    }
}
