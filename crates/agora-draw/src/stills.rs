//! Pictures made elsewhere, for the end of the deck: each is one SVG file that carries its own
//! title and text, and one style file serves them all.

use std::fmt;

/// The pictures and the styles they share.
#[derive(Debug, Clone, Default)]
pub struct Stills {
    pub(crate) style: String,
    pub(crate) pictures: Vec<Still>,
}

/// One picture.
#[derive(Debug, Clone)]
pub(crate) struct Still {
    pub(crate) title: String,
    pub(crate) says: String,
    pub(crate) svg: String,
}

/// Why a picture cannot go on a slide.
#[derive(Debug, PartialEq, Eq)]
pub enum StillError {
    /// The file does not open with `<svg class="still"`.
    NotAStill,
    /// It has no `<title>` or no `<desc>`.
    NoWords,
    /// It or the style holds a script, a link or an address, which no page may.
    Active(&'static str),
}

impl fmt::Display for StillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StillError::NotAStill => write!(f, "it does not open with <svg class=\"still\""),
            StillError::NoWords => write!(f, "it needs a <title> and a <desc>"),
            StillError::Active(what) => write!(f, "it holds {what}, which a page may not"),
        }
    }
}

impl std::error::Error for StillError {}

/// What would run or load something, in a picture or a style.
const ACTIVE: [&str; 8] = [
    "<script", "<foreign", "<image", "<a ", "href", "url(", "@import", "</style",
];

fn passive(text: &str) -> Result<(), StillError> {
    let text = text.to_ascii_lowercase();
    ACTIVE
        .into_iter()
        .find(|what| text.contains(what))
        .map_or(Ok(()), |what| Err(StillError::Active(what)))
}

impl Stills {
    /// No picture yet, and the styles for those that come.
    pub fn new(style: String) -> Result<Stills, StillError> {
        passive(&style)?;
        Ok(Stills {
            style,
            pictures: Vec::new(),
        })
    }

    /// Adds a picture from its file's text.
    pub fn add(&mut self, svg: String) -> Result<(), StillError> {
        if !svg.starts_with("<svg class=\"still\"") {
            return Err(StillError::NotAStill);
        }
        passive(&svg)?;
        let word = |tag: &str| {
            let from = svg.find(&format!("<{tag}>"))? + tag.len() + 2;
            let to = from + svg[from..].find(&format!("</{tag}>"))?;
            Some(svg[from..to].to_string())
        };
        let (Some(title), Some(says)) = (word("title"), word("desc")) else {
            return Err(StillError::NoWords);
        };
        self.pictures.push(Still { title, says, svg });
        Ok(())
    }

    /// How many pictures there are.
    pub fn len(&self) -> usize {
        self.pictures.len()
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_brings_its_words_and_nothing_that_runs() {
        let mut stills = Stills::new("path{fill:none}".into()).unwrap();
        let good = "<svg class=\"still\" viewBox=\"0 0 1 1\"><title>A</title><desc>B</desc></svg>";
        stills.add(good.into()).unwrap();
        assert_eq!((stills.len(), stills.is_empty()), (1, false));
        assert_eq!(stills.pictures[0].title, "A");
        assert_eq!(stills.pictures[0].says, "B");
        assert_eq!(stills.add("<p>".into()), Err(StillError::NotAStill));
        let bare = "<svg class=\"still\"></svg>";
        assert_eq!(stills.add(bare.into()), Err(StillError::NoWords));
        let script = good.replace("</svg>", "<SCRIPT>1</SCRIPT></svg>");
        assert_eq!(stills.add(script), Err(StillError::Active("<script")));
        assert!(Stills::new("a{background:url(x)}".into()).is_err());
    }
}
