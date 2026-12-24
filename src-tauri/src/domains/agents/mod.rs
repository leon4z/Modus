// Purpose: Work out, without writing anything, what an agent loads on its own or inside a project.

mod claude_code;
mod codex;
mod commands;
mod general;
mod hooks;
mod plugins;
mod profiles;
mod projects;
mod sources;
mod types;

pub use commands::*;
pub use types::*;

#[cfg(test)]
mod tests;
