// Purpose: Product-domain module for MCP source listing and entry-level edits.

mod adding;
mod commands;
mod dialects;
mod listing;

pub use commands::*;
pub(crate) use listing::*;
