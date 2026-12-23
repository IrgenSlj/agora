//! Asks whether a description is still true once its crate's opening comment has moved on.
//!
//! Not a `Check`: the older comment comes from Git, which only `agora check` asks. It names a
//! crate and the words; a person decides, so it never fails a run.

use crate::short;
use agora_model::{Finding, Level, NodeId};

/// Fewer new words than this are a rewording. Measured on 65 crates: of the 8 this names, 5 were
/// out of date; naming one new word adds 3 more, of which 1 was.
const ENOUGH: usize = 2;
/// How many of the words a finding shows.
const SHOWN: usize = 5;
/// Words of three letters or more that say nothing about what a crate does.
const EMPTY: [&str; 38] = [
    "and", "any", "are", "both", "but", "can", "does", "each", "every", "for", "from", "has",
    "have", "how", "into", "its", "itself", "not", "nothing", "one", "only", "than", "that", "the",
    "their", "them", "then", "they", "this", "under", "was", "were", "what", "when", "which",
    "who", "with", "without",
];

/// The words that carry meaning, in order, each with the part that `arc` and `arcs` share.
fn words(text: &str) -> Vec<(String, String)> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| w.chars().count() > 2 && !EMPTY.contains(&w.as_str()))
        .map(|w| (stem(&w), w))
        .collect()
}

/// A plural `s` goes, then the first five letters stand for the word.
fn stem(word: &str) -> String {
    word.strip_suffix('s')
        .unwrap_or(word)
        .chars()
        .take(5)
        .collect()
}

/// Compares a crate's opening paragraph `now` with the one it had `then`, when its description
/// was last written.
pub fn finding(id: &NodeId, description: &str, then: &str, now: &str) -> Option<Finding> {
    let mut known: Vec<String> = [description, then]
        .iter()
        .flat_map(|text| words(text))
        .map(|(stem, _)| stem)
        .collect();
    let mut new = Vec::new();
    for (stem, word) in words(now) {
        if !known.contains(&stem) {
            known.push(stem);
            new.push(word);
        }
    }
    if new.len() < ENOUGH {
        return None;
    }
    let more = match new.len().saturating_sub(SHOWN) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    new.truncate(SHOWN);
    Some(crate::finding(
        "stale",
        Level::Warn,
        id,
        format!(
            "{} may have outgrown its description. Its opening comment now also says: {}{more}. \
             Reword the description, or the comment.",
            short(id),
            new.join(", ")
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(description: &str, then: &str, now: &str) -> Option<String> {
        let id = NodeId("crate:r/a".into());
        finding(&id, description, then, now).map(|f| {
            assert_eq!((f.check.as_str(), f.level), ("stale", Level::Warn));
            f.message
        })
    }

    #[test]
    fn new_words_that_the_description_lacks_are_named_in_order() {
        let m = ask(
            "Closed bodies of flat faces",
            "Closed bodies of flat faces.",
            "Closed bodies of flat and cylindrical faces, with arcs.",
        );
        assert_eq!(
            m.as_deref(),
            Some(
                "r/a may have outgrown its description. Its opening comment now also says: \
                 cylindrical, arcs. Reword the description, or the comment."
            )
        );
    }

    #[test]
    fn a_description_that_has_the_words_is_not_named() {
        let now = "Flat faces, cylinders and an arc.";
        assert_eq!(
            ask("Flat faces, arcs, a cylinder", "Flat faces.", now),
            None
        );
    }

    #[test]
    fn a_rewording_is_not_named() {
        let then = "Reads one song and its history.";
        assert_eq!(ask("A song", then, then), None);
        assert_eq!(ask("A song", then, "Reads its history, and one song"), None);
        assert_eq!(
            ask("A song", then, "Reads one project and its history."),
            None
        );
    }

    #[test]
    fn a_long_list_is_cut_and_counted() {
        let m = ask("x", "x", "alpha bravo charlie delta foxtrot golf hotel").expect("named");
        assert!(
            m.contains("alpha, bravo, charlie, delta, foxtrot and 2 more."),
            "{m}"
        );
    }
}
