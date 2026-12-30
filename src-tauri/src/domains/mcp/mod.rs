// Purpose: Product-domain module for MCP source listing and entry-level edits.

pub(crate) mod adding;
mod commands;
pub(crate) mod dialects;
mod listing;

pub use commands::*;
pub(crate) use listing::*;
