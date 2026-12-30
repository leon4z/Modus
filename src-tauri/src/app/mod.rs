// Purpose: Application runtime composition and startup wiring.

mod open_file;
mod quit_guard;
mod runtime;
pub(crate) mod startup;
mod window_layout;

pub use runtime::run;
