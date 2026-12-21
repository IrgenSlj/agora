//! The neon wordmark for a truecolor terminal: pixels drawn from the Confu typeface, coloured
//! from `theme.json`, two pixels a cell under the upper half block.

/// Pixels drawn from the Confu typeface by `scripts/wordmark.py`: a licence notice, `W H`,
/// then H rows of W pixels, each three hex digits: letter, solid cover and light, 0 to f.
const PIXELS: &str = include_str!("wordmark.txt");

/// The line under the letters.
const SUBTITLE: &str = "SOFTWARE FACTORY";

type Rgb = [u8; 3];

/// The wordmark's size in pixels.
fn size() -> (usize, usize) {
    let line = PIXELS.lines().find(|l| !l.starts_with('#'));
    let mut n = line
        .expect("a size line")
        .split(' ')
        .map(|v| v.parse().expect("a pixel count"));
    (n.next().expect("a width"), n.next().expect("a height"))
}

/// The rows of pixels.
fn rows() -> impl Iterator<Item = &'static str> {
    PIXELS.lines().filter(|l| !l.starts_with('#')).skip(1)
}

/// The columns the board takes.
pub(crate) fn width() -> usize {
    size().0
}

/// One pixel: its letter, its solid cover and its light.
fn pixel(row: &str, x: usize) -> (usize, u8, u8) {
    let digit = |i: usize| {
        let c = char::from(row.as_bytes()[3 * x + i]);
        c.to_digit(16).expect("a hex digit") as u8
    };
    (usize::from(digit(0)), digit(1), digit(2))
}

/// The first and last column where some letter's solid shows.
fn ink_columns() -> (usize, usize) {
    let inked = |x: &usize| rows().any(|r| pixel(r, *x).1 > 0);
    let first = (0..width()).find(inked).expect("ink");
    let last = (0..width()).rev().find(inked).expect("ink");
    (first, last)
}

/// A theme colour written `#rrggbb`.
fn hex(c: Option<&str>) -> Rgb {
    let c = c
        .and_then(|c| c.strip_prefix('#'))
        .expect("a #rrggbb colour");
    let at = |i: usize| u8::from_str_radix(&c[i..i + 2], 16).expect("hex digits");
    [at(0), at(2), at(4)]
}

/// One layer of the wordmark's colours, a colour a letter.
fn colours(layer: &str) -> Vec<Rgb> {
    let theme = agora_model::theme("wordmark").get(layer);
    let list = theme.and_then(|v| v.as_array()).expect("wordmark colours");
    list.iter().map(|c| hex(c.as_str())).collect()
}

/// The solid over the background by its cover, then the neon over both by its light.
fn blend(bg: Rgb, solid: Rgb, neon: Rgb, cover: u8, light: u8) -> Rgb {
    let mix = |a: f64, b: f64, k: u8| a + (b - a) * f64::from(k) / 15.0;
    std::array::from_fn(|i| {
        let under = mix(f64::from(bg[i]), f64::from(solid[i]), cover);
        mix(under, f64::from(neon[i]), light).round() as u8
    })
}

/// The escape that sets the foreground (38) or background (48) colour.
fn code(layer: u8, [r, g, b]: Rgb) -> String {
    format!("\x1b[{layer};2;{r};{g};{b}m")
}

/// The board: the wordmark two pixels a cell, then SOFTWARE FACTORY spread across the
/// letters' ink, each letter in the next neon colour, all on the theme's dark background.
pub(crate) fn board() -> Vec<String> {
    let (solid, neon) = (colours("solid"), colours("neon"));
    let bg = hex(agora_model::theme("dark")
        .get("bg")
        .and_then(|v| v.as_str()));
    let colour = |row: &str, x: usize| {
        let (i, cover, light) = pixel(row, x);
        blend(bg, solid[i], neon[i], cover, light)
    };
    let rows: Vec<&str> = rows().collect();
    let mut out = Vec::new();
    for pair in rows.chunks(2) {
        let (mut line, mut fg, mut back) = (String::new(), None, None);
        for x in 0..width() {
            let (top, bottom) = (colour(pair[0], x), pair.get(1).map_or(bg, |r| colour(r, x)));
            if fg != Some(top) {
                line.push_str(&code(38, top));
                fg = Some(top);
            }
            if back != Some(bottom) {
                line.push_str(&code(48, bottom));
                back = Some(bottom);
            }
            line.push('▀');
        }
        line.push_str("\x1b[0m");
        out.push(line);
    }
    let (first, last) = ink_columns();
    let gaps = SUBTITLE.chars().count() - 1;
    let mut cells = vec![None; width()];
    for (k, (i, ch)) in SUBTITLE
        .char_indices()
        .filter(|(_, c)| *c != ' ')
        .enumerate()
    {
        let x = first + ((last - first) * i + gaps / 2) / gaps;
        cells[x] = Some((ch, neon[k % neon.len()]));
    }
    let mut line = code(48, bg);
    for cell in cells {
        match cell {
            Some((ch, c)) => {
                line.push_str(&code(38, c));
                line.push(ch);
            }
            None => line.push(' '),
        }
    }
    line.push_str("\x1b[0m");
    out.push(line);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text a line shows, its colour codes removed.
    fn visible(line: &str) -> String {
        let mut out = String::new();
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                chars.by_ref().find(|&c| c == 'm');
            } else {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn the_board_is_the_wordmark_then_the_subtitle() {
        let lines = board();
        let (w, h) = size();
        assert_eq!((w, h), (84, 20));
        assert_eq!(width(), w);
        assert_eq!(lines.len(), h / 2 + 1);
        for line in &lines {
            assert_eq!(visible(line).chars().count(), w, "{line:?}");
            assert!(line.ends_with("\x1b[0m"));
        }
        assert!(
            lines[..h / 2]
                .iter()
                .all(|l| visible(l).chars().all(|c| c == '▀'))
        );
        let sub = visible(lines.last().expect("a subtitle row"));
        assert_eq!(sub.replace(' ', ""), "SOFTWAREFACTORY");
        // The subtitle spans the letters' ink, from the first column to the last.
        let ink = ink_columns();
        assert_eq!(sub.find('S'), Some(ink.0));
        assert_eq!(sub.trim_end().chars().count(), ink.1 + 1);
    }

    #[test]
    fn a_pixel_blends_background_solid_and_light() {
        let (bg, solid, neon) = ([13, 11, 8], [9, 141, 178], [198, 133, 255]);
        assert_eq!(blend(bg, solid, neon, 0, 0), bg);
        assert_eq!(blend(bg, solid, neon, 15, 0), solid);
        assert_eq!(blend(bg, solid, neon, 15, 15), neon);
        assert_eq!(blend(bg, solid, neon, 0, 15), neon);
        assert_eq!(blend([0, 0, 0], [30, 30, 30], neon, 15, 0), [30, 30, 30]);
        assert_eq!(
            blend([0, 0, 0], [30, 60, 90], [0, 0, 0], 15, 5),
            [20, 40, 60]
        );
    }

    #[test]
    fn the_board_takes_its_colours_from_the_theme() {
        let text = board().concat();
        let bg = hex(agora_model::theme("dark")
            .get("bg")
            .and_then(|v| v.as_str()));
        assert!(text.contains(&format!("48;2;{};{};{}m", bg[0], bg[1], bg[2])));
        let theme = |layer: &str| -> Vec<Rgb> {
            let list = agora_model::theme("wordmark")
                .get(layer)
                .and_then(|v| v.as_array());
            list.expect("wordmark colours")
                .iter()
                .map(|c| hex(c.as_str()))
                .collect()
        };
        let shows = |[r, g, b]: Rgb| text.contains(&format!("2;{r};{g};{b}m"));
        // A pixel all solid and unlit shows its letter's solid colour exactly.
        let solid = theme("solid");
        let unlit: Vec<usize> = rows()
            .flat_map(|r| (0..width()).map(move |x| pixel(r, x)))
            .filter(|&(_, cover, light)| cover == 15 && light == 0)
            .map(|(i, _, _)| i)
            .collect();
        assert!(!unlit.is_empty());
        assert!(unlit.iter().all(|&i| shows(solid[i])));
        // Every neon colour lights a letter of the subtitle.
        assert!(theme("neon").into_iter().all(shows));
    }

    #[test]
    fn the_pixels_carry_the_typeface_licence() {
        let notice = PIXELS.lines().next().expect("a first line");
        assert!(notice.starts_with("# Drawn from the Confu typeface"));
        assert!(notice.contains("Reserved Font Name \"Confu\""));
        assert!(notice.contains("SIL Open Font License 1.1"));
    }
}
