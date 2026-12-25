//! Local coding agent connections. A process starts only after user confirmation.
#![forbid(unsafe_code)]

mod catalog;
mod library;

pub use catalog::{Launch, LaunchError, Profile, Transport, builtins};
pub use library::{Bookmark, Library};

#[cfg(test)]
#[path = "../test/catalog.rs"]
mod tests;
