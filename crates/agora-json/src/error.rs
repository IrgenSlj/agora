use std::fmt;

/// What went wrong while reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    /// The text ended too early.
    UnexpectedEnd,
    /// A character that does not fit the grammar here.
    UnexpectedChar(char),
    /// A number that breaks the grammar.
    InvalidNumber,
    /// A number too large for a double.
    NumberOutOfRange,
    /// A bad escape inside a string.
    InvalidEscape,
    /// A `\u` surrogate with no partner, or in the wrong order.
    LoneSurrogate,
    /// A raw control character inside a string.
    ControlInString,
    /// A member name used twice in one object.
    DuplicateKey(String),
    /// More than 128 levels of nesting.
    TooDeep,
    /// Something after the value other than whitespace.
    TrailingContent,
    /// The bytes are not UTF-8.
    InvalidUtf8,
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd => f.write_str("unexpected end of input"),
            Self::UnexpectedChar(c) => write!(f, "unexpected character {c:?}"),
            Self::InvalidNumber => f.write_str("invalid number"),
            Self::NumberOutOfRange => f.write_str("number out of range"),
            Self::InvalidEscape => f.write_str("invalid escape"),
            Self::LoneSurrogate => f.write_str("lone surrogate"),
            Self::ControlInString => f.write_str("control character in string"),
            Self::DuplicateKey(key) => write!(f, "duplicate key {key:?}"),
            Self::TooDeep => f.write_str("nesting too deep"),
            Self::TrailingContent => f.write_str("content after the value"),
            Self::InvalidUtf8 => f.write_str("invalid UTF-8"),
        }
    }
}

/// A reading error with its place in the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// What went wrong.
    pub kind: ErrorKind,
    /// Byte offset in the input.
    pub offset: usize,
    /// Line, counting from 1.
    pub line: usize,
    /// Column in characters, counting from 1.
    pub column: usize,
}

impl Error {
    pub(crate) fn at(kind: ErrorKind, text: &str, offset: usize) -> Self {
        let before = text.get(..offset).unwrap_or(text);
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let column = before[start..].chars().count() + 1;
        Self {
            kind,
            offset,
            line,
            column,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.kind
        )
    }
}

impl std::error::Error for Error {}
