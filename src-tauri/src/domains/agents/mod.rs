// Purpose: Work out, without writing anything, what an agent loads on its own or inside a project.

mod claude_code;
mod codex;
mod commands;
mod editing;
mod general;
mod hook_source;
mod hooks;
mod places;
mod plugins;
mod profiles;
mod projects;
mod removal;
mod sources;
mod types;
mod written;

pub(crate) use hooks::masked;

pub use commands::*;
pub use types::*;

#[cfg(test)]
mod tests;
