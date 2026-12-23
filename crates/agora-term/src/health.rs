//! The `agora health` text: a block per repository, what to look at first at the top.

use crate::one_line;
use agora_work::health::{Health, RULES};

/// How many places of a rule the page of several repositories, or of one, names.
const FEW: usize = 1;
const MORE: usize = 3;

/// One block per repository; with `full`, every place.
pub fn render_health(all: &[(String, Health)], full: bool) -> String {
    let most = match all.len() {
        _ if full => usize::MAX,
        1 => MORE,
        _ => FEW,
    };
    let mut out = String::new();
    for (at, (repo, health)) in all.iter().enumerate() {
        if at > 0 {
            out.push('\n');
        }
        let t = health.tests;
        out.push_str(&format!(
            "HEALTH  {}  {} tests: {} beside the code, {} in files of their own, {} in tests/\n",
            one_line(repo),
            t.beside + t.own_file + t.folder,
            t.beside,
            t.own_file,
            t.folder
        ));
        let mut fine = Vec::new();
        for (rule, line) in RULES.iter().zip(&health.lines) {
            if line.places.is_empty() {
                fine.push(rule.id);
                continue;
            }
            let count = line.places.len();
            out.push_str(&format!("{count:5}  {:14}  {}\n", rule.id, rule.says));
            for p in line.places.iter().take(most) {
                let place = format!("{}:{}  {}", p.path, p.line, p.what);
                out.push_str(&format!("       {}\n", one_line(&place)));
            }
            if count > most && most == MORE {
                out.push_str(&format!("       and {} more: --full\n", count - most));
            }
        }
        if !fine.is_empty() {
            out.push_str(&format!("    0  {}\n", fine.join(", ")));
        }
    }
    out.push_str("\nmore: agora practice (settings), agora check (structure), agora dupes (copies), agora speed (days)\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use agora_work::health::{Line, Place, Tests};

    fn health(count: usize) -> Health {
        let place = |n: usize| Place {
            path: "src/a.rs".into(),
            line: n as u32,
            what: "odd\n\x1b[0m".into(),
        };
        let lines = RULES.iter().map(|rule| Line {
            rule: rule.id,
            places: match rule.id {
                "unused" => (1..=count).map(place).collect(),
                _ => Vec::new(),
            },
        });
        Health {
            lines: lines.collect(),
            tests: Tests::default(),
        }
    }

    #[test]
    fn a_page_names_the_first_places_and_how_many_are_left() {
        let one = render_health(&[("r".into(), health(5))], false);
        assert_eq!(one.matches("src/a.rs:").count(), 3, "{one}");
        assert!(one.contains("    5  unused"), "{one}");
        assert!(one.contains("and 2 more: --full"), "{one}");
        assert!(
            one.contains("    0  debug-only, long-functions, long-tests"),
            "{one}"
        );
        assert!(
            !one.contains('\x1b'),
            "a file's text gives no orders to the screen"
        );
        let full = render_health(&[("r".into(), health(5))], true);
        assert_eq!(full.matches("src/a.rs:").count(), 5);
        let two = render_health(&[("r".into(), health(5)), ("s".into(), health(1))], false);
        assert_eq!(two.matches("src/a.rs:").count(), 2, "{two}");
        assert!(!two.contains("--full"));
    }
}
