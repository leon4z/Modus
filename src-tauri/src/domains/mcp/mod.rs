// Purpose: Product-domain module for MCP source listing and entry-level edits.

mod antigravity_writeback;
mod commands;
mod listing;

pub use commands::*;
pub(crate) use listing::*;
