//! Strict JSON with no dependencies.
//!
//! Specifications implemented:
//!
//! - RFC 8259 (JSON): the reader takes only this grammar.
//! - RFC 7493 (I-JSON): no duplicate member names, no lone surrogates in `\u`
//!   escapes, and every number fits a double.
//! - RFC 8785 (JSON Canonicalization Scheme): [`to_canonical`].
//! - ECMAScript `Number::toString`: the text of every number written.
//!
//! Choices:
//!
//! - A [`Number`] is a finite `f64`. Integers are exact only within 2^53.
//! - Objects keep the order of their members. Lookup is linear.
//! - Nesting is limited to 128 levels of arrays and objects.
//! - The reader never panics and never recurses past that limit.
//! - [`to_string_pretty`] writes what `JSON.stringify(v, null, 2)` writes.
//! - Typed conversion is two traits, [`ToJson`] and [`FromJson`], with no macros.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

mod error;
mod number;
mod read;
mod typed;
mod value;
mod write;

pub use error::{Error, ErrorKind};
pub use number::Number;
pub use read::{MAX_DEPTH, parse, parse_bytes};
pub use typed::{FromJson, FromJsonError, ObjectReader, ToJson, obj};
pub use value::{Object, Value};
pub use write::{to_canonical, to_string, to_string_pretty};
