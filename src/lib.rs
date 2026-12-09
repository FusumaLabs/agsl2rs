//! AGSL to Rust: a typed translator for the GLSL subset the Porsche app themes use, and the generator that turns their
//! programs into pixshade effects.
//!
//! Everything becomes plain Rust over `pixshade_math::glsl` (a `Gen` trait for the builtins), so the same source runs on
//! the CPU and compiles with rust-gpu. Every expression is typed, scalars are splatted where GLSL broadcasts, ints are
//! converted where GLSL converts, and anything unknown stops the run with the file and line.

pub mod ast;
pub mod compose;
pub mod emit;
pub mod error;
pub mod parse;
pub mod spec;
pub mod standalone;
pub mod themes;
pub mod tracks;
pub mod unit;

pub use error::{Error, Result};
