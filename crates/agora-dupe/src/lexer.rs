//! The lexer of `agora-lex`, with names, literals and lifetimes normalised to one symbol each.

use agora_lex::KEYWORDS;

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

/// Turns Rust source into normalised tokens.
///
/// Comments and white space are skipped. Names, literals and lifetimes each become
/// one symbol; keywords and punctuation stay. Operators are split into single characters.
pub fn tokens(text: &str) -> Vec<Token> {
    agora_lex::tokens(text)
        .iter()
        .map(|t| {
            let kind = match t.kind {
                agora_lex::Kind::Ident => Kind::Ident,
                agora_lex::Kind::Literal => Kind::Literal,
                agora_lex::Kind::Lifetime => Kind::Lifetime,
                agora_lex::Kind::Keyword => match KEYWORDS.iter().find(|k| **k == t.text) {
                    Some(k) => Kind::Keyword(k),
                    None => Kind::Ident,
                },
                agora_lex::Kind::Punct => Kind::Punct(t.text.chars().next().unwrap_or(' ')),
            };
            Token { kind, line: t.line }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(s: &str) -> Vec<Kind> {
        tokens(s).iter().map(|t| t.kind).collect()
    }

    #[test]
    fn names_and_literals_become_one_symbol() {
        assert_eq!(
            kinds("let x = 42;"),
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
    fn lifetimes_are_one_symbol() {
        assert_eq!(
            kinds("&'a str"),
            vec![Kind::Punct('&'), Kind::Lifetime, Kind::Ident]
        );
        assert_eq!(kinds("&'b str"), kinds("&'a str"));
    }

    #[test]
    fn lines_pass_through() {
        let t = tokens("// one\nfn f() {}\n");
        assert_eq!(t[0].kind, Kind::Keyword("fn"));
        assert_eq!(t[0].line, 2);
    }
}
