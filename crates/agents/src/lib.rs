//! Local coding agent connections. A process starts only after user confirmation.
#![forbid(unsafe_code)]

mod catalog;
mod library;
mod protocol;
mod session;
pub mod terminal;

pub use session::{Answer, Choice, Control, Decision, Event, Input, connect};

pub use catalog::{Launch, LaunchError, Profile, Transport, builtins};
pub use library::{Bookmark, Library};

#[cfg(test)]
#[path = "../test/catalog.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "../test/session.rs"]
mod session_tests;
