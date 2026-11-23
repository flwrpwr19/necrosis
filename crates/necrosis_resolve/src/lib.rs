//! Incremental queries for Necrosis source files.

#![deny(unsafe_code)]

pub mod query;
mod resolve;
mod scope;

pub use resolve::{Definition, Module, Reference, Resolved, SymbolId, Target};
