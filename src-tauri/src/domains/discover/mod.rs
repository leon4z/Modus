//! Finds skills on skills.sh and GitHub. A repository is kept in memory while it is open, so
//! what gets added is exactly what was shown. Before the user adds something, only Modus's own
//! cache is written.
mod archive;
mod cache;
mod commands;
mod fetch;
mod link;

pub use commands::*;
