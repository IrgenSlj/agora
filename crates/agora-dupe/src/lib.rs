//! Finds code that appears in more than one crate.
//!
//! A copy still matches after its names are changed and its literals differ.
//! The text goes through a lexer, then every name and literal becomes one symbol,
//! then winnowing picks a small set of fingerprints, then fingerprints are matched
//! across files. This crate does no I/O: callers pass the text.

#![cfg_attr(not(test), warn(clippy::unwrap_used))]
#![forbid(unsafe_code)]

mod lexer;
mod matcher;
mod winnow;

pub use lexer::{Kind, Token, tokens};
pub use matcher::{Options, Place, SourceFile, Twin, find};
pub use winnow::fingerprints;
