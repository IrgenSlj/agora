//! A lexer for Rust source. It never panics, whatever the input.

/// What a token is, after normalising.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Any name that is not a keyword.
    Ident,
    /// Any literal: string, char, number, `true` or `false`.
    Literal,
    /// Any lifetime.
    Lifetime,
    /// A keyword, kept as it is.
    Keyword(&'static str),
    /// One punctuation character, kept as it is.
    Punct(char),
}

/// A token and the line it starts on, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// What it is.
    pub kind: Kind,
    /// The line it starts on.
    pub line: u32,
}

const KEYWORDS: [&str; 37] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use",
    "where", "while", "union",
];

fn is_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_part(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

struct Lexer {
    c: Vec<char>,
    i: usize,
    line: u32,
}

impl Lexer {
    fn at(&self, i: usize) -> Option<char> {
        self.c.get(i).copied()
    }

    fn bump(&mut self) {
        if self.at(self.i) == Some('\n') {
            self.line += 1;
        }
        self.i += 1;
    }

    fn skip_line(&mut self) {
        while self.at(self.i).is_some_and(|c| c != '\n') {
            self.i += 1;
        }
    }

    fn skip_block(&mut self) {
        self.i += 2;
        let mut depth = 1;
        while depth > 0 && self.i < self.c.len() {
            match (self.c[self.i], self.at(self.i + 1)) {
                ('/', Some('*')) => {
                    depth += 1;
                    self.i += 2;
                }
                ('*', Some('/')) => {
                    depth -= 1;
                    self.i += 2;
                }
                _ => self.bump(),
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
                    if self.i < self.c.len() {
                        self.bump();
                    }
                }
                _ => self.bump(),
            }
        }
    }

    /// Reads a raw string; `self.i` is on the first `#` or the quote.
    /// Returns false, having moved nowhere, when it is not a raw string.
    fn raw_string(&mut self) -> bool {
        let mut j = self.i;
        while self.at(j) == Some('#') {
            j += 1;
        }
        if self.at(j) != Some('"') {
            return false;
        }
        let hashes = j - self.i;
        self.i = j + 1;
        while self.i < self.c.len() {
            if self.c[self.i] == '"' && (1..=hashes).all(|n| self.at(self.i + n) == Some('#')) {
                self.i += 1 + hashes;
                return true;
            }
            self.bump();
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
                        self.i += 1;
                    }
                }
                _ => self.i += 1,
            }
        }
    }

    fn number(&mut self) {
        let hex = self.at(self.i) == Some('0') && matches!(self.at(self.i + 1), Some('x' | 'X'));
        while let Some(c) = self.at(self.i) {
            let exponent_sign = matches!(c, '+' | '-')
                && !hex
                && self.i > 0
                && matches!(self.c[self.i - 1], 'e' | 'E')
                && self.at(self.i + 1).is_some_and(|d| d.is_ascii_digit());
            let fraction = c == '.' && self.at(self.i + 1).is_some_and(|d| d.is_ascii_digit());
            if is_part(c) || exponent_sign || fraction {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn word(&mut self) -> String {
        let start = self.i;
        while self.at(self.i).is_some_and(is_part) {
            self.i += 1;
        }
        self.c[start..self.i].iter().collect()
    }
}

/// Turns Rust source into normalised tokens.
///
/// Comments and white space are skipped. Names, literals and lifetimes each become
/// one symbol; keywords and punctuation stay. Operators are split into single characters.
pub fn tokens(text: &str) -> Vec<Token> {
    let mut lx = Lexer {
        c: text.chars().collect(),
        i: 0,
        line: 1,
    };
    let mut out = Vec::new();
    while let Some(c) = lx.at(lx.i) {
        let line = lx.line;
        let mut push = |kind| out.push(Token { kind, line });
        if c.is_whitespace() {
            lx.bump();
        } else if c == '/' && lx.at(lx.i + 1) == Some('/') {
            lx.skip_line();
        } else if c == '/' && lx.at(lx.i + 1) == Some('*') {
            lx.skip_block();
        } else if c == '"' {
            lx.string();
            push(Kind::Literal);
        } else if c == '\'' {
            let next = lx.at(lx.i + 1);
            if next == Some('\\') || lx.at(lx.i + 2) == Some('\'') {
                lx.char_lit();
                push(Kind::Literal);
            } else if next.is_some_and(is_start) {
                lx.i += 1;
                lx.word();
                push(Kind::Lifetime);
            } else {
                lx.i += 1;
                push(Kind::Punct('\''));
            }
        } else if c.is_ascii_digit() {
            lx.number();
            push(Kind::Literal);
        } else if is_start(c) {
            let word = lx.word();
            let next = lx.at(lx.i);
            match (word.as_str(), next) {
                ("b" | "c", Some('"')) => {
                    lx.string();
                    push(Kind::Literal);
                }
                ("b", Some('\'')) => {
                    lx.char_lit();
                    push(Kind::Literal);
                }
                ("r" | "br" | "cr", Some('"' | '#')) if lx.raw_string() => push(Kind::Literal),
                ("r", Some('#')) if lx.at(lx.i + 1).is_some_and(is_start) => {
                    lx.i += 1;
                    lx.word();
                    push(Kind::Ident);
                }
                ("true" | "false", _) => push(Kind::Literal),
                _ => match KEYWORDS.iter().find(|k| **k == word) {
                    Some(k) => push(Kind::Keyword(k)),
                    None => push(Kind::Ident),
                },
            }
        } else {
            lx.i += 1;
            push(Kind::Punct(c));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<Kind> {
        tokens(s).iter().map(|t| t.kind).collect()
    }

    #[test]
    fn names_and_literals_become_one_symbol() {
        let k = kinds("let x = 42;");
        assert_eq!(
            k,
            vec![
                Kind::Keyword("let"),
                Kind::Ident,
                Kind::Punct('='),
                Kind::Literal,
                Kind::Punct(';')
            ]
        );
        assert_eq!(kinds("let yy = \"s\";"), kinds("let x = 7;"));
    }

    #[test]
    fn comments_are_skipped_and_lines_counted() {
        let t = tokens("// one\n/* a /* nested */ b */\n/// doc\nfn f() {}\n");
        assert_eq!(t[0].kind, Kind::Keyword("fn"));
        assert_eq!(t[0].line, 4);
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
            vec![Kind::Punct('&'), Kind::Lifetime, Kind::Ident]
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
    }

    #[test]
    fn no_prefix_of_a_tricky_sample_panics() {
        let sample = "fn é<'a>(x: &'a str) -> r#type { /* open /* nested */ \
            let s = r##\"raw \"# still\"##; let b = br#\"b\"#; let c = b'\\''; \
            let t = '\\u{1F600}'; let w = 'é'; let n = 1.5e+3_f64 + 0x1F; \
            // end\n \"unterminated";
        let chars: Vec<char> = sample.chars().collect();
        for n in 0..=chars.len() {
            let prefix: String = chars[..n].iter().collect();
            let _ = tokens(&prefix);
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
        ] {
            let _ = tokens(s);
        }
    }
}
