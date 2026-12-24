//! Finds skills on skills.sh and GitHub. A repository is kept in memory while it is open, so
//! what gets added is exactly what was shown, and nothing is written before the user adds it.
mod archive;
mod commands;
mod fetch;
mod link;

pub use commands::*;
