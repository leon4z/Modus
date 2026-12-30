// Purpose: Shared backend platform services for storage, environment, registry, filesystem, and log writing.

pub mod config;
pub(crate) mod config_writeback;
pub mod env;
pub(crate) mod lock;
pub mod logging;
#[cfg(target_os = "macos")]
pub mod macos_package;
pub(crate) mod outside;
pub mod programs;
pub(crate) mod running;
pub mod tool_adapters;
pub mod tool_capabilities;
pub mod tool_catalog;
