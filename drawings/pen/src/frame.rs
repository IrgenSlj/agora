//! One frame of a drawing: its shapes and names, as a picture of its own or as a change to the page.
use crate::{Block, Camera, Eye, bounds, edges, num};

pub struct Frame {
    pub shapes: Vec<(String, String)>,
    /// Class, place, and whether it shows.
    pub names: Vec<(String, (f64, f64), bool)>,
    /// Blocks that hid one another in a ring: should be none.
    pub rings: usize,
}

impl Frame {
    /// The whole frame; `texts` are the words of its names, in the same order.
    pub fn svg<'a>(&self, texts: impl Iterator<Item = &'a str>) -> String {
        let mut out = String::new();
        for (class, path) in &self.shapes {
            out.push_str(&format!("<path class=\"{class}\" d=\"{path}\"/>\n"));
        }
        for ((class, at, on), text) in self.names.iter().zip(texts) {
            let mut line = format!(
                "<text class=\"{class}{}\" x=\"",
                if *on { "" } else { " off" }
            );
            num(&mut line, at.0);
            line.push_str("\" y=\"");
            num(&mut line, at.1);
            out.push_str(&format!("{line}\">{text}</text>\n"));
        }
        out
    }
    /// Each shape and name as a line of its class and place, for a page that has the words already.
    pub fn patch(&self) -> String {
        let mut out = String::new();
        for (class, path) in &self.shapes {
            out.push_str(class);
            out.push('\t');
            out.push_str(path);
            out.push('\n');
        }
        for (class, at, on) in &self.names {
            out.push_str(class);
            out.push_str(if *on { "\t" } else { " off\t" });
            num(&mut out, at.0);
            out.push('\t');
            num(&mut out, at.1);
            out.push('\n');
        }
        out
    }
}

/// How far these blocks reach on the page for a camera with zoom 1 and no shift: left, top, right, bottom.
pub fn reach(yaw: f64, pitch: f64, blocks: impl Iterator<Item = Block>) -> [f64; 4] {
    let eye = Eye::new(
        Camera {
            yaw,
            pitch,
            zoom: 1.0,
            pan: (0.0, 0.0),
        }
        .lens(),
    );
    let corners = blocks
        .flat_map(|(lo, hi)| edges(lo, hi))
        .flat_map(|(a, b)| [a, b]);
    bounds(corners.map(|p| eye.at(p)))
}
