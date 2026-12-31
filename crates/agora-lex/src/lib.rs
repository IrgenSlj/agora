//! A lexer for Rust source. It never panics, whatever the input.
//!
//! Tokens are faithful: each one keeps the exact slice of the source it came from.
//! Comments and white space are skipped. Operators are split into single characters.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A name that is not a keyword, including raw names such as `r#match`.
    Ident,
    /// A keyword.
    Keyword,
    /// A literal: string, char, number, `true` or `false`.
    Literal,
    /// A lifetime such as `'a`.
    Lifetime,
    /// One punctuation character.
    Punct,
}

/// A token, its exact text and the line it starts on, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    /// What it is.
    pub kind: Kind,
    /// The exact slice of the source.
    pub text: &'a str,
    /// The line it starts on.
    pub line: u32,
}

/// The keywords. `union` is not here: in Rust it is a keyword only in some places.
pub const KEYWORDS: [&str; 36] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use",
    "where", "while",
];

fn is_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

struct Lexer<'a> {
    text: &'a str,
    i: usize,
}

impl Lexer<'_> {
    /// The character at byte `i`, if `i` is on a character boundary inside the text.
    fn at(&self, i: usize) -> Option<char> {
        self.text.get(i..).and_then(|s| s.chars().next())
    }

    fn byte(&self, i: usize) -> Option<u8> {
        self.text.as_bytes().get(i).copied()
    }

    fn len_at(&self, i: usize) -> usize {
        self.at(i).map_or(1, char::len_utf8)
    }

    fn step(&mut self) {
        self.i += self.len_at(self.i);
    }

    fn end(&self) -> bool {
        self.i >= self.text.len()
    }

    fn skip_line(&mut self) {
        while self.at(self.i).is_some_and(|c| c != '\n') {
            self.step();
        }
    }

    fn skip_block(&mut self) {
        self.i += 2;
        let mut depth = 1;
        while depth > 0 && !self.end() {
            match (self.byte(self.i), self.byte(self.i + 1)) {
                (Some(b'/'), Some(b'*')) => {
                    depth += 1;
                    self.i += 2;
                }
                (Some(b'*'), Some(b'/')) => {
                    depth -= 1;
                    self.i += 2;
                }
                _ => self.step(),
            }
        }
    }

    /// Reads a quoted string; `self.i` is on the opening quote.
    fn string(&mut self) {
        self.i += 1;
        while let Some(c) = self.at(self.i) {
            match c {
                '"' => {
                    self.i += 1;
                    return;
                }
                '\\' => {
                    self.i += 1;
                    if !self.end() {
                        self.step();
                    }
                }
                _ => self.step(),
            }
        }
    }

    /// Reads a raw string; `self.i` is on the first `#` or the quote.
    /// Returns false, having moved nowhere, when it is not a raw string.
    fn raw_string(&mut self) -> bool {
        let mut j = self.i;
        while self.byte(j) == Some(b'#') {
            j += 1;
        }
        if self.byte(j) != Some(b'"') {
            return false;
        }
        let hashes = j - self.i;
        self.i = j + 1;
        while !self.end() {
            if self.byte(self.i) == Some(b'"')
                && (1..=hashes).all(|n| self.byte(self.i + n) == Some(b'#'))
            {
                self.i += 1 + hashes;
                return true;
            }
            self.step();
        }
        true
    }

    /// Reads a char literal; `self.i` is on the opening quote.
    fn char_lit(&mut self) {
        self.i += 1;
        while let Some(c) = self.at(self.i) {
            match c {
                '\'' => {
                    self.i += 1;
                    return;
                }
                '\n' => return,
                '\\' => {
                    self.i += 1;
                    if self.at(self.i).is_some_and(|c| c != '\n') {
                        self.step();
                    }
                }
                _ => self.step(),
            }
        }
    }

    fn number(&mut self) {
        let hex =
            self.byte(self.i) == Some(b'0') && matches!(self.byte(self.i + 1), Some(b'x' | b'X'));
        while let Some(c) = self.at(self.i) {
            let exponent_sign = matches!(c, '+' | '-')
                && !hex
                && self.i > 0
                && matches!(self.byte(self.i - 1), Some(b'e' | b'E'))
                && self.byte(self.i + 1).is_some_and(|d| d.is_ascii_digit());
            let fraction = c == '.' && self.byte(self.i + 1).is_some_and(|d| d.is_ascii_digit());
            if is_part(c) || exponent_sign || fraction {
                self.step();
            } else {
                break;
            }
        }
    }

    fn word(&mut self) -> &str {
        let start = self.i;
        while self.at(self.i).is_some_and(is_part) {
            self.step();
        }
        &self.text[start..self.i]
    }
}

/// Turns Rust source into tokens.
///
/// Comments and white space are skipped. Each token keeps its exact text.
/// Operators are split into single characters.
pub fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut lx = Lexer { text, i: 0 };
    let mut out = Vec::new();
    let mut line = 1u32;
    let mut counted = 0usize;
    while let Some(c) = lx.at(lx.i) {
        let start = lx.i;
        let mut kind = Kind::Punct;
        if c.is_whitespace() {
            lx.step();
            continue;
        } else if c == '/' && lx.byte(lx.i + 1) == Some(b'/') {
            lx.skip_line();
            continue;
        } else if c == '/' && lx.byte(lx.i + 1) == Some(b'*') {
            lx.skip_block();
            continue;
        } else if c == '"' {
            lx.string();
            kind = Kind::Literal;
        } else if c == '\'' {
            let next = lx.at(lx.i + 1);
            let after = next.and_then(|n| lx.at(lx.i + 1 + n.len_utf8()));
            if next == Some('\\') || after == Some('\'') {
                lx.char_lit();
                kind = Kind::Literal;
            } else if next.is_some_and(is_start) {
                lx.i += 1;
                lx.word();
                kind = Kind::Lifetime;
            } else {
                lx.i += 1;
            }
        } else if c.is_ascii_digit() {
            lx.number();
            kind = Kind::Literal;
        } else if is_start(c) {
            let word = lx.word().to_string();
            let next = lx.byte(lx.i);
            kind = match (word.as_str(), next) {
                ("b" | "c", Some(b'"')) => {
                    lx.string();
                    Kind::Literal
                }
                ("b", Some(b'\'')) => {
                    lx.char_lit();
                    Kind::Literal
                }
                ("r" | "br" | "cr", Some(b'"' | b'#')) if lx.raw_string() => Kind::Literal,
                ("r", Some(b'#')) if lx.at(lx.i + 1).is_some_and(is_start) => {
                    lx.i += 1;
                    lx.word();
                    Kind::Ident
                }
                ("true" | "false", _) => Kind::Literal,
                _ if KEYWORDS.contains(&word.as_str()) => Kind::Keyword,
                _ => Kind::Ident,
            };
        } else {
            lx.step();
        }
        line += text.as_bytes()[counted..start]
            .iter()
            .filter(|b| **b == b'\n')
            .count() as u32;
        counted = start;
        out.push(Token {
            kind,
            text: &text[start..lx.i],
            line,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<Kind> {
        tokens(s).iter().map(|t| t.kind).collect()
    }

    fn texts(s: &str) -> Vec<&str> {
        tokens(s).iter().map(|t| t.text).collect()
    }

    #[test]
    fn tokens_keep_their_exact_text() {
        assert_eq!(texts("let x = 42;"), vec!["let", "x", "=", "42", ";"]);
        assert_eq!(
            kinds("let x = 42;"),
            vec![
                Kind::Keyword,
                Kind::Ident,
                Kind::Punct,
                Kind::Literal,
                Kind::Punct
            ]
        );
        assert_eq!(texts("&'a str"), vec!["&", "'a", "str"]);
    }

    #[test]
    fn comments_are_skipped_and_lines_counted() {
        let t = tokens("// one\n/* a /* nested */ b */\n/// doc\nfn f() {}\n");
        assert_eq!(t[0].kind, Kind::Keyword);
        assert_eq!(t[0].text, "fn");
        assert_eq!(t[0].line, 4);
    }

    #[test]
    fn lines_count_inside_literals() {
        let t = tokens("\"a\nb\" x");
        assert_eq!(t[0].line, 1);
        assert_eq!(t[1].line, 2);
    }

    #[test]
    fn strings_of_every_kind_are_one_literal() {
        for s in [
            r#""a \" b""#,
            r###"r#"a "quoted" b"#"###,
            r####"r###"x "## y"###"####,
            r#"b"bytes""#,
            r##"br#"raw bytes"#"##,
            r#"c"c string""#,
            "\"multi\nline\"",
        ] {
            assert_eq!(kinds(s), vec![Kind::Literal], "{s}");
            assert_eq!(texts(s), vec![s], "{s}");
        }
    }

    #[test]
    fn chars_and_lifetimes_differ() {
        assert_eq!(kinds("'a'"), vec![Kind::Literal]);
        assert_eq!(kinds("'\\n'"), vec![Kind::Literal]);
        assert_eq!(kinds("b'x'"), vec![Kind::Literal]);
        assert_eq!(kinds("'a"), vec![Kind::Lifetime]);
        assert_eq!(kinds("'static"), vec![Kind::Lifetime]);
        assert_eq!(
            kinds("&'a str"),
            vec![Kind::Punct, Kind::Lifetime, Kind::Ident]
        );
    }

    #[test]
    fn numbers_are_one_literal() {
        for s in [
            "1_000u64",
            "0xFFu8",
            "0o17",
            "0b1010",
            "1.5e-3f32",
            "2E+10",
            "3.14",
        ] {
            assert_eq!(kinds(s), vec![Kind::Literal], "{s}");
        }
        assert_eq!(kinds("1..2").len(), 4);
    }

    #[test]
    fn raw_identifiers_are_names() {
        assert_eq!(kinds("r#match"), vec![Kind::Ident]);
        assert_eq!(texts("r#match"), vec!["r#match"]);
    }

    #[test]
    fn true_false_are_literals_and_union_is_a_name() {
        assert_eq!(kinds("true false"), vec![Kind::Literal, Kind::Literal]);
        assert_eq!(kinds("union"), vec![Kind::Ident]);
        assert!(!KEYWORDS.contains(&"union"));
    }

    #[test]
    fn non_ascii_text_keeps_its_slices() {
        assert_eq!(
            texts("fn é() { 'é' }"),
            vec!["fn", "é", "(", ")", "{", "'é'", "}"]
        );
    }

    #[test]
    fn no_prefix_of_a_tricky_sample_panics() {
        let sample = "fn é<'a>(x: &'a str) -> r#type { /* open /* nested */ \
            let s = r##\"raw \"# still\"##; let b = br#\"b\"#; let c = b'\\''; \
            let t = '\\u{1F600}'; let w = 'é'; let n = 1.5e+3_f64 + 0x1F; \
            // end\n \"unterminated";
        let ends: Vec<usize> = sample
            .char_indices()
            .map(|(i, _)| i)
            .chain([sample.len()])
            .collect();
        for n in ends {
            let _ = tokens(&sample[..n]);
        }
        for s in [
            "r",
            "r#",
            "r#\"",
            "b'",
            "'",
            "\"",
            "/*",
            "0x",
            "1e",
            "'\\",
            "c\"",
            "br##\"x\"",
            "'é",
            "\"\\é",
        ] {
            let _ = tokens(s);
        }
    }
}
