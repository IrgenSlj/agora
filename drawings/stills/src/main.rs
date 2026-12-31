//! `stills PLANS OUT`: the pictures for the slides, one SVG file each, in the order they are shown.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
use std::path::PathBuf;

/// A picture: its plan file; its drawing, story and step; how it is turned; its title and its text.
type Still = (
    &'static str,
    (u32, u32, usize),
    (f64, f64),
    (&'static str, &'static str),
);

const STILLS: [Still; 6] = [
    (
        "request",
        (0, 0, 6),
        (45.0, 27.0),
        (
            "June as a factory",
            "One request rides from the window to the model and back. The model only reads a page and answers.",
        ),
    ),
    (
        "june",
        (0, 0, 5),
        (28.0, 32.0),
        (
            "June’s MCP server as a process",
            "MCP is the plug an AI app uses to call a program’s tools. A call enters by the door and leaves as a reply.",
        ),
    ),
    (
        "confustudio",
        (0, 0, 5),
        (28.0, 32.0),
        (
            "Confustudio’s MCP server as a process",
            "The same machines, another song: the gate has a post for each permission you gave at the start.",
        ),
    ),
    (
        "ludwig",
        (0, 0, 5),
        (28.0, 32.0),
        (
            "Ludwig’s MCP server as a process",
            "The same machines over a building model.",
        ),
    ),
    (
        "confustudio",
        (1, 0, 4),
        (35.0, 22.0),
        (
            "Confustudio’s MCP server, the cube opened",
            "The four floors of the server, pulled apart, with the call on its way down.",
        ),
    ),
    (
        "ludwig",
        (1, 0, 4),
        (35.0, 22.0),
        (
            "Ludwig’s MCP server, the cube opened",
            "The four floors of the server, pulled apart, with the call on its way down.",
        ),
    ),
];

fn main() -> std::io::Result<()> {
    let folders: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [plans, out] = &folders[..] else {
        eprintln!("usage: stills PLANS OUT");
        std::process::exit(2);
    };
    for (n, (plan, which, turn, words)) in STILLS.into_iter().enumerate() {
        let text = std::fs::read_to_string(plans.join(format!("{plan}.plan")))?;
        let draw = if plan == "request" {
            june::still
        } else {
            mcp::still
        };
        std::fs::write(
            out.join(format!("{}-{plan}.svg", n + 1)),
            draw(&text, which, turn, words),
        )?;
    }
    Ok(())
}
