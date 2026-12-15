use crate::error::{Error, ErrorKind};
use crate::number::Number;
use crate::object::Object;
use crate::value::Value;

/// The deepest nesting of arrays and objects the reader accepts.
pub const MAX_DEPTH: usize = 128;

/// Reads one JSON value from text. Strict RFC 8259 with the I-JSON rules.
pub fn parse(text: &str) -> Result<Value, Error> {
    let mut p = Parser {
        text,
        bytes: text.as_bytes(),
        pos: 0,
    };
    let value = p.value(0)?;
    p.space();
    if p.pos != p.bytes.len() {
        return Err(p.error(ErrorKind::TrailingContent, p.pos));
    }
    Ok(value)
}

/// Like [`parse`], for bytes. Checks UTF-8 first.
pub fn parse_bytes(bytes: &[u8]) -> Result<Value, Error> {
    match std::str::from_utf8(bytes) {
        Ok(text) => parse(text),
        Err(e) => {
            let good = e.valid_up_to();
            let prefix = std::str::from_utf8(&bytes[..good]).unwrap_or("");
            Err(Error::at(ErrorKind::InvalidUtf8, prefix, good))
        }
    }
}

struct Parser<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl Parser<'_> {
    fn error(&self, kind: ErrorKind, offset: usize) -> Error {
        Error::at(kind, self.text, offset)
    }

    fn unexpected(&self) -> Error {
        let kind = match self.text.get(self.pos..).and_then(|t| t.chars().next()) {
            Some(c) => ErrorKind::UnexpectedChar(c),
            None => ErrorKind::UnexpectedEnd,
        };
        self.error(kind, self.pos)
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn space(&mut self) {
        while let Some(b' ' | b'\t' | b'\n' | b'\r') = self.peek() {
            self.pos += 1;
        }
    }

    fn literal(&mut self, word: &str, value: Value) -> Result<Value, Error> {
        if self.bytes[self.pos..].starts_with(word.as_bytes()) {
            self.pos += word.len();
            return Ok(value);
        }
        for (i, expect) in word.bytes().enumerate() {
            if self.bytes.get(self.pos + i) != Some(&expect) {
                self.pos += i;
                break;
            }
        }
        Err(self.unexpected())
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        self.space();
        match self.peek() {
            Some(b'{') => self.enter(depth, Self::object),
            Some(b'[') => self.enter(depth, Self::array),
            Some(b'"') => self.string().map(Value::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b't') => self.literal("true", Value::Bool(true)),
            Some(b'f') => self.literal("false", Value::Bool(false)),
            Some(b'n') => self.literal("null", Value::Null),
            _ => Err(self.unexpected()),
        }
    }

    fn enter(
        &mut self,
        depth: usize,
        f: fn(&mut Self, usize) -> Result<Value, Error>,
    ) -> Result<Value, Error> {
        if depth + 1 > MAX_DEPTH {
            return Err(self.error(ErrorKind::TooDeep, self.pos));
        }
        self.pos += 1;
        f(self, depth + 1)
    }

    fn object(&mut self, depth: usize) -> Result<Value, Error> {
        let mut members: Vec<(String, Value)> = Vec::new();
        let mut offsets: Vec<usize> = Vec::new();
        self.space();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(Object::new()));
        }
        loop {
            self.space();
            if self.peek() != Some(b'"') {
                return Err(self.unexpected());
            }
            let at = self.pos;
            let key = self.string()?;
            self.space();
            if self.peek() != Some(b':') {
                return Err(self.unexpected());
            }
            self.pos += 1;
            let value = self.value(depth)?;
            members.push((key, value));
            offsets.push(at);
            self.space();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.unexpected()),
            }
        }
        if let Some((key, at)) = duplicate(&members, &offsets) {
            return Err(self.error(ErrorKind::DuplicateKey(key), at));
        }
        Ok(Value::Object(Object::from_members(members)))
    }

    fn array(&mut self, depth: usize) -> Result<Value, Error> {
        let mut items = Vec::new();
        self.space();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.value(depth)?);
            self.space();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                _ => return Err(self.unexpected()),
            }
        }
    }

    fn string(&mut self) -> Result<String, Error> {
        self.pos += 1;
        let mut out = String::new();
        let mut run = self.pos;
        loop {
            let Some(b) = self.peek() else {
                return Err(self.error(ErrorKind::UnexpectedEnd, self.pos));
            };
            match b {
                b'"' => {
                    out.push_str(&self.text[run..self.pos]);
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    out.push_str(&self.text[run..self.pos]);
                    self.escape(&mut out)?;
                    run = self.pos;
                }
                0..=0x1f => return Err(self.error(ErrorKind::ControlInString, self.pos)),
                _ => self.pos += 1,
            }
        }
    }

    /// Reads one escape. `pos` is at the backslash.
    fn escape(&mut self, out: &mut String) -> Result<(), Error> {
        let start = self.pos;
        let Some(&e) = self.bytes.get(start + 1) else {
            return Err(self.error(ErrorKind::UnexpectedEnd, self.bytes.len()));
        };
        self.pos = start + 2;
        let c = match e {
            b'"' => '"',
            b'\\' => '\\',
            b'/' => '/',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'u' => {
                let unit = self.hex4()?;
                let code = match unit {
                    0xd800..=0xdbff => {
                        if !self.bytes[self.pos..].starts_with(b"\\u") {
                            return Err(self.error(ErrorKind::LoneSurrogate, start));
                        }
                        self.pos += 2;
                        match self.hex4()? {
                            low @ 0xdc00..=0xdfff => {
                                0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00)
                            }
                            _ => return Err(self.error(ErrorKind::LoneSurrogate, start)),
                        }
                    }
                    0xdc00..=0xdfff => return Err(self.error(ErrorKind::LoneSurrogate, start)),
                    unit => unit,
                };
                char::from_u32(code).ok_or_else(|| self.error(ErrorKind::InvalidEscape, start))?
            }
            _ => return Err(self.error(ErrorKind::InvalidEscape, start)),
        };
        out.push(c);
        Ok(())
    }

    fn hex4(&mut self) -> Result<u32, Error> {
        let mut unit = 0;
        for i in 0..4 {
            let Some(&b) = self.bytes.get(self.pos + i) else {
                return Err(self.error(ErrorKind::UnexpectedEnd, self.bytes.len()));
            };
            let Some(digit) = char::from(b).to_digit(16) else {
                return Err(self.error(ErrorKind::InvalidEscape, self.pos - 2));
            };
            unit = unit * 16 + digit;
        }
        self.pos += 4;
        Ok(unit)
    }

    fn digits(&mut self) -> usize {
        let start = self.pos;
        while let Some(b'0'..=b'9') = self.peek() {
            self.pos += 1;
        }
        self.pos - start
    }

    fn number(&mut self) -> Result<Value, Error> {
        let start = self.pos;
        let bad = |p: &Self| p.error(ErrorKind::InvalidNumber, start);
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if let Some(b'0'..=b'9') = self.peek() {
                    return Err(bad(self));
                }
            }
            Some(b'1'..=b'9') => {
                self.digits();
            }
            _ => return Err(bad(self)),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if self.digits() == 0 {
                return Err(bad(self));
            }
        }
        if let Some(b'e' | b'E') = self.peek() {
            self.pos += 1;
            if let Some(b'+' | b'-') = self.peek() {
                self.pos += 1;
            }
            if self.digits() == 0 {
                return Err(bad(self));
            }
        }
        let n: f64 = self.text[start..self.pos].parse().map_err(|_| bad(self))?;
        match Number::from_f64(n) {
            Some(n) => Ok(Value::Number(n)),
            None => Err(self.error(ErrorKind::NumberOutOfRange, start)),
        }
    }
}

/// The first repeated name, with the offset of its second use.
fn duplicate(members: &[(String, Value)], offsets: &[usize]) -> Option<(String, usize)> {
    let mut order: Vec<usize> = (0..members.len()).collect();
    order.sort_unstable_by(|&a, &b| members[a].0.cmp(&members[b].0).then(a.cmp(&b)));
    let mut found: Option<(String, usize)> = None;
    for pair in order.windows(2) {
        if members[pair[0]].0 == members[pair[1]].0 {
            let at = offsets[pair[1]];
            if found.as_ref().is_none_or(|(_, best)| at < *best) {
                found = Some((members[pair[1]].0.clone(), at));
            }
        }
    }
    found
}
