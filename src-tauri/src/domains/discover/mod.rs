//! Finds skills on skills.sh and GitHub, MCP servers in GitHub's directory, and the plugins
//! the makers of the agents offer. A skill repository is kept in memory while it is open, so
//! what gets added is exactly what was shown. Before the user adds something, only Modus's own
//! cache is written.
mod archive;
mod cache;
mod commands;
mod fetch;
mod link;
mod plugins;
mod servers;

pub(crate) use archive::Skill;
pub(crate) use fetch::Match;

pub use commands::*;
pub use plugins::*;
